use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;

/// The configuration being snapshotted. The home sits behind it, but this
/// context does not know that.
pub trait ConfigStore: Send + Sync {
    /// The current configuration, or `None` while there is nothing worth
    /// keeping (e.g. a refresh against a broken controller returned no devices).
    fn export(&self) -> Option<Value>;

    /// Replaces the current configuration.
    fn import(&self, config: Value) -> Result<(), String>;
}

/// Where the snapshots are kept.
#[async_trait]
pub trait SnapshotRepository: Send + Sync {
    async fn save(&self, config: &Value) -> Result<(), String>;
    async fn load_latest(&self) -> Result<Option<Value>, String>;
    /// The snapshot with the most devices (the latest of them). A controller that was emptied or is
    /// being rebuilt saves smaller snapshots, and the full one is what a restore needs.
    async fn load_richest(&self) -> Result<Option<Value>, String>;
}

#[derive(Clone)]
pub struct Snapshots {
    repository: Arc<dyn SnapshotRepository>,
    config: Arc<dyn ConfigStore>,
}

impl Snapshots {
    pub fn new(repository: Arc<dyn SnapshotRepository>, config: Arc<dyn ConfigStore>) -> Self {
        Self { repository, config }
    }

    /// Persists the current configuration. Skipped when the store has
    /// nothing to export, so a broken controller never clobbers the last good
    /// state. Returns whether a snapshot was written.
    pub async fn save_current(&self) -> Result<bool, String> {
        let Some(config) = self.config.export() else {
            return Ok(false);
        };
        self.repository.save(&config).await?;
        Ok(true)
    }

    /// The snapshot with the most devices, or `None` if nothing was saved yet.
    pub async fn richest(&self) -> Result<Option<Value>, String> {
        self.repository.load_richest().await
    }

    /// Loads the latest snapshot and replaces the current configuration.
    pub async fn restore_latest(&self) -> Result<(), String> {
        let Some(config) = self.repository.load_latest().await? else {
            return Err("No config snapshot available to restore.".to_string());
        };
        self.config.import(config)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::json;

    use super::*;

    #[derive(Default)]
    struct Shelf(Mutex<Vec<Value>>);

    #[async_trait]
    impl SnapshotRepository for Shelf {
        async fn save(&self, config: &Value) -> Result<(), String> {
            self.0.lock().unwrap().push(config.clone());
            Ok(())
        }
        async fn load_latest(&self) -> Result<Option<Value>, String> {
            Ok(self.0.lock().unwrap().last().cloned())
        }
        async fn load_richest(&self) -> Result<Option<Value>, String> {
            let shelf = self.0.lock().unwrap();
            let size = |config: &Value| config["devices"].as_object().map_or(0, |d| d.len());
            Ok(shelf
                .iter()
                .rev()
                .max_by_key(|config| size(config))
                .cloned())
        }
    }

    struct Config(Mutex<Option<Value>>);

    impl ConfigStore for Config {
        fn export(&self) -> Option<Value> {
            self.0.lock().unwrap().clone()
        }
        fn import(&self, config: Value) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(config);
            Ok(())
        }
    }

    #[tokio::test]
    async fn an_empty_configuration_never_replaces_a_good_snapshot() {
        let shelf = Arc::new(Shelf::default());
        let config = Arc::new(Config(Mutex::new(Some(json!({"devices": 3})))));
        let snapshots = Snapshots::new(shelf.clone(), config.clone());
        assert!(snapshots.save_current().await.unwrap());

        *config.0.lock().unwrap() = None;
        assert!(!snapshots.save_current().await.unwrap());
        assert_eq!(shelf.0.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_latest_snapshot_is_restored() {
        let shelf = Arc::new(Shelf::default());
        let config = Arc::new(Config(Mutex::new(Some(json!({"devices": 3})))));
        let snapshots = Snapshots::new(shelf, config.clone());
        snapshots.save_current().await.unwrap();
        *config.0.lock().unwrap() = Some(json!({"devices": 0}));

        snapshots.restore_latest().await.unwrap();
        assert_eq!(config.export(), Some(json!({"devices": 3})));
    }

    #[tokio::test]
    async fn restoring_without_a_snapshot_is_an_error() {
        let snapshots = Snapshots::new(
            Arc::new(Shelf::default()),
            Arc::new(Config(Mutex::new(None))),
        );
        assert!(snapshots.restore_latest().await.is_err());
    }
}
