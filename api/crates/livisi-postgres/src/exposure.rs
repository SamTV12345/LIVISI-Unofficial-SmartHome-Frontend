use async_trait::async_trait;
use livisi_exposure::application::{ExposureStore, ProtocolStore, StoreError};
use livisi_exposure::domain::{DeviceId, Protocol};
use livisi_infrastructure::Database;

/// Which devices each protocol may see, one row per protocol and device.
#[derive(Clone)]
pub struct PostgresExposureStore {
    database: Database,
}

impl PostgresExposureStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists exposure_selection (
                    protocol text not null,
                    device_id text not null,
                    selected_at timestamptz not null default now(),
                    primary key (protocol, device_id)
                );
                create table if not exists exposure_switch (
                    protocol text primary key,
                    enabled boolean not null
                );
                create table if not exists exposure_protocol_state (
                    protocol text not null,
                    key text not null,
                    value bytea not null,
                    primary key (protocol, key)
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create the exposure tables: {}", err))?;
        Ok(Self { database })
    }
}

fn failed(err: impl std::fmt::Display) -> StoreError {
    StoreError(err.to_string())
}

#[async_trait]
impl ExposureStore for PostgresExposureStore {
    async fn enabled_or(&self, protocol: &Protocol, initial: bool) -> Result<bool, StoreError> {
        let client = self.database.client().await.map_err(failed)?;
        client
            .execute(
                "insert into exposure_switch (protocol, enabled) values ($1, $2)
                 on conflict do nothing",
                &[&protocol.as_str(), &initial],
            )
            .await
            .map_err(failed)?;
        let row = client
            .query_one(
                "select enabled from exposure_switch where protocol = $1",
                &[&protocol.as_str()],
            )
            .await
            .map_err(failed)?;
        Ok(row.get("enabled"))
    }

    async fn set_enabled(&self, protocol: &Protocol, enabled: bool) -> Result<(), StoreError> {
        self.database
            .client()
            .await
            .map_err(failed)?
            .execute(
                "insert into exposure_switch (protocol, enabled) values ($1, $2)
                 on conflict (protocol) do update set enabled = excluded.enabled",
                &[&protocol.as_str(), &enabled],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }

    async fn selected(&self, protocol: &Protocol) -> Result<Vec<DeviceId>, StoreError> {
        let rows = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query(
                "select device_id from exposure_selection where protocol = $1 order by device_id",
                &[&protocol.as_str()],
            )
            .await
            .map_err(failed)?;
        Ok(rows
            .iter()
            .map(|row| DeviceId(row.get("device_id")))
            .collect())
    }

    async fn set_selected(
        &self,
        protocol: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), StoreError> {
        let client = self.database.client().await.map_err(failed)?;
        if selected {
            client
                .execute(
                    "insert into exposure_selection (protocol, device_id) values ($1, $2)
                     on conflict do nothing",
                    &[&protocol.as_str(), &device.0],
                )
                .await
        } else {
            client
                .execute(
                    "delete from exposure_selection where protocol = $1 and device_id = $2",
                    &[&protocol.as_str(), &device.0],
                )
                .await
        }
        .map_err(failed)?;
        Ok(())
    }
}

#[async_trait]
impl ProtocolStore for PostgresExposureStore {
    async fn load(&self, protocol: &Protocol, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let row = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query_opt(
                "select value from exposure_protocol_state where protocol = $1 and key = $2",
                &[&protocol.as_str(), &key],
            )
            .await
            .map_err(failed)?;
        Ok(row.map(|row| row.get("value")))
    }

    async fn store(&self, protocol: &Protocol, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.database
            .client()
            .await
            .map_err(failed)?
            .execute(
                "insert into exposure_protocol_state (protocol, key, value) values ($1, $2, $3)
                 on conflict (protocol, key) do update set value = excluded.value",
                &[&protocol.as_str(), &key, &value],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }

    async fn remove(&self, protocol: &Protocol, key: &str) -> Result<(), StoreError> {
        self.database
            .client()
            .await
            .map_err(failed)?
            .execute(
                "delete from exposure_protocol_state where protocol = $1 and key = $2",
                &[&protocol.as_str(), &key],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> PostgresExposureStore {
        let url = std::env::var("LIVISI_TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres:postgres@127.0.0.1:55002/postgres".to_string()
        });
        let schema = format!("x_{}", uuid_like());
        Database::connect(&url)
            .unwrap()
            .client()
            .await
            .unwrap_or_else(|e| panic!("the test database is not reachable: {e}"))
            .batch_execute(&format!("create schema {schema}"))
            .await
            .unwrap();
        let mut config: tokio_postgres::Config = url.parse().unwrap();
        config.options(format!("-c search_path={schema}"));
        PostgresExposureStore::new(Database::from_config(config).unwrap())
            .await
            .unwrap()
    }

    fn uuid_like() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("{nanos}_{}", std::process::id())
    }

    #[tokio::test]
    async fn a_selection_is_kept_per_protocol_and_can_be_taken_back() {
        let store = store().await;
        let matter = Protocol::new("matter").unwrap();
        let mqtt = Protocol::new("mqtt").unwrap();
        let plug = DeviceId::from("plug-1");

        store.set_selected(&matter, &plug, true).await.unwrap();
        store.set_selected(&matter, &plug, true).await.unwrap();
        assert_eq!(store.selected(&matter).await.unwrap(), vec![plug.clone()]);
        assert!(store.selected(&mqtt).await.unwrap().is_empty());

        store.set_selected(&matter, &plug, false).await.unwrap();
        assert!(store.selected(&matter).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_first_answer_to_whether_a_protocol_is_on_is_kept_until_somebody_changes_it() {
        let store = store().await;
        let matter = Protocol::new("matter").unwrap();
        let homekit = Protocol::new("homekit").unwrap();

        assert!(store.enabled_or(&matter, true).await.unwrap());
        assert!(store.enabled_or(&matter, false).await.unwrap());
        assert!(!store.enabled_or(&homekit, false).await.unwrap());

        store.set_enabled(&matter, false).await.unwrap();
        assert!(!store.enabled_or(&matter, true).await.unwrap());
        store.set_enabled(&homekit, true).await.unwrap();
        assert!(store.enabled_or(&homekit, false).await.unwrap());
    }

    #[tokio::test]
    async fn protocol_state_is_kept_per_protocol_and_key_and_replaced_on_store() {
        let store = store().await;
        let matter = Protocol::new("matter").unwrap();
        let mqtt = Protocol::new("mqtt").unwrap();

        assert_eq!(
            ProtocolStore::load(&store, &matter, "k").await.unwrap(),
            None
        );
        ProtocolStore::store(&store, &matter, "k", &[1, 2, 3])
            .await
            .unwrap();
        ProtocolStore::store(&store, &matter, "k", &[9])
            .await
            .unwrap();
        assert_eq!(
            ProtocolStore::load(&store, &matter, "k").await.unwrap(),
            Some(vec![9])
        );
        assert_eq!(ProtocolStore::load(&store, &mqtt, "k").await.unwrap(), None);

        ProtocolStore::remove(&store, &matter, "k").await.unwrap();
        ProtocolStore::remove(&store, &matter, "k").await.unwrap();
        assert_eq!(
            ProtocolStore::load(&store, &matter, "k").await.unwrap(),
            None
        );
    }
}
