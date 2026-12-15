use std::sync::Arc;

use serde_json::Value;

use crate::repository::SnapshotRepository;

/// The port to the configuration being snapshotted. The registry sits behind
/// it, but this context does not know that.
pub trait ConfigStore: Send + Sync {
    /// The current configuration, or `None` while there is nothing worth
    /// keeping (e.g. a refresh against a broken SHC returned no devices).
    fn export(&self) -> Option<Value>;

    /// Replaces the current configuration.
    fn import(&self, config: Value) -> Result<(), String>;
}

#[derive(Clone)]
pub struct Snapshots {
    repository: SnapshotRepository,
    config: Arc<dyn ConfigStore>,
}

impl Snapshots {
    pub fn new(repository: SnapshotRepository, config: Arc<dyn ConfigStore>) -> Self {
        Self { repository, config }
    }

    /// Persists the current configuration. Skipped when the store has
    /// nothing to export, so a broken SHC never clobbers the last good state.
    /// Returns whether a snapshot was written.
    pub async fn save_current(&self) -> Result<bool, String> {
        let Some(config) = self.config.export() else {
            return Ok(false);
        };
        self.repository.save(&config).await?;
        Ok(true)
    }

    /// Loads the latest snapshot and replaces the current configuration.
    pub async fn restore_latest(&self) -> Result<(), String> {
        let Some(config) = self.repository.load_latest().await? else {
            return Err("No config snapshot available to restore.".to_string());
        };
        self.config.import(config)
    }
}
