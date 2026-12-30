use async_trait::async_trait;
use livisi_infrastructure::Database;
use livisi_shc_mode::store::{DeviceMeta, Pairing, ShcStore, StoredLocation};

/// The Postgres adapter for the SHC engine's [`ShcStore`] port: the gateway's own
/// network key and the devices it has paired live in their own tables here; the
/// device keys the user uploaded are read from the shared `device_keys` table
/// (owned by `PostgresDeviceKeysRepository`).
pub struct PostgresShcStore {
    database: Database,
}

impl PostgresShcStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {err}"))?
            .batch_execute(
                "
                create table if not exists shc_network_key (
                    only_one boolean primary key default true check (only_one),
                    key bytea not null
                );
                create table if not exists shc_paired_devices (
                    address text primary key,
                    sgtin text not null,
                    security_sequence bytea not null,
                    paired_at timestamptz not null default now()
                );
                alter table shc_paired_devices add column if not exists name text;
                alter table shc_paired_devices add column if not exists location text;
                alter table shc_paired_devices add column if not exists device_type text;
                alter table shc_paired_devices add column if not exists tags text;
                create table if not exists shc_locations (
                    id text primary key,
                    name text not null,
                    location_type text not null
                );
                create table if not exists shc_home_setup (
                    only_one boolean primary key default true check (only_one),
                    setup text not null
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create the SHC tables: {err}"))?;
        Ok(Self { database })
    }
}

#[async_trait]
impl ShcStore for PostgresShcStore {
    async fn network_key(&self, fresh: &[u8; 16]) -> Result<[u8; 16], String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the network key: {err}"))?;
        let fresh: &[u8] = fresh;
        client
            .execute(
                "insert into shc_network_key (key) values ($1) on conflict do nothing",
                &[&fresh],
            )
            .await
            .map_err(|err| format!("Could not store the network key: {err}"))?;
        let row = client
            .query_one("select key from shc_network_key", &[])
            .await
            .map_err(|err| format!("Could not read the network key: {err}"))?;
        let bytes: Vec<u8> = row.get("key");
        bytes
            .try_into()
            .map_err(|_| "The stored network key is not 16 bytes".to_string())
    }

    async fn device_key(&self, sgtin: &str) -> Result<Option<String>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the device key: {err}"))?;
        let row = client
            .query_opt(
                "select key from device_keys where sgtin = $1 limit 1",
                &[&sgtin],
            )
            .await
            .map_err(|err| format!("Could not read the device key: {err}"))?;
        Ok(row.map(|row| row.get("key")))
    }

    async fn device_keys(&self) -> Result<Vec<(String, String)>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the device keys: {err}"))?;
        let rows = client
            .query("select sgtin, key from device_keys", &[])
            .await
            .map_err(|err| format!("Could not read the device keys: {err}"))?;
        Ok(rows
            .into_iter()
            .map(|row| (row.get("sgtin"), row.get("key")))
            .collect())
    }

    async fn remember_pairing(
        &self,
        address: &str,
        sgtin: &str,
        security_sequence: [u8; 4],
        device_type: &str,
    ) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not store the pairing: {err}"))?;
        let sequence: &[u8] = &security_sequence;
        // An empty type is stored as NULL, so re-pairing without a type never wipes a known one.
        let device_type = (!device_type.is_empty()).then_some(device_type);
        client
            .execute(
                "
                insert into shc_paired_devices (address, sgtin, security_sequence, device_type)
                values ($1, $2, $3, $4)
                on conflict (address) do update
                    set sgtin = excluded.sgtin,
                        security_sequence = excluded.security_sequence,
                        device_type = coalesce(excluded.device_type, shc_paired_devices.device_type),
                        paired_at = now()
                ",
                &[&address, &sgtin, &sequence, &device_type],
            )
            .await
            .map_err(|err| format!("Could not store the pairing: {err}"))?;
        Ok(())
    }

    async fn pairing(&self, address: &str) -> Result<Option<Pairing>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the pairing: {err}"))?;
        let row = client
            .query_opt(
                "select sgtin, security_sequence from shc_paired_devices where address = $1",
                &[&address],
            )
            .await
            .map_err(|err| format!("Could not read the pairing: {err}"))?;
        row.map(|row| {
            let sequence: Vec<u8> = row.get("security_sequence");
            let security_sequence = sequence
                .try_into()
                .map_err(|_| "A stored security sequence is not 4 bytes".to_string())?;
            Ok(Pairing {
                sgtin: row.get("sgtin"),
                security_sequence,
            })
        })
        .transpose()
    }

    async fn paired_devices(&self) -> Result<Vec<(String, Pairing)>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the pairings: {err}"))?;
        let rows = client
            .query(
                "select address, sgtin, security_sequence from shc_paired_devices",
                &[],
            )
            .await
            .map_err(|err| format!("Could not read the pairings: {err}"))?;
        rows.into_iter()
            .map(|row| {
                let sequence: Vec<u8> = row.get("security_sequence");
                let security_sequence = sequence
                    .try_into()
                    .map_err(|_| "A stored security sequence is not 4 bytes".to_string())?;
                Ok((
                    row.get("address"),
                    Pairing {
                        sgtin: row.get("sgtin"),
                        security_sequence,
                    },
                ))
            })
            .collect()
    }

    async fn set_device_meta(
        &self,
        address: &str,
        name: Option<&str>,
        location: Option<&str>,
    ) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not store the device metadata: {err}"))?;
        client
            .execute(
                "update shc_paired_devices set name = $2, location = $3 where address = $1",
                &[&address, &name, &location],
            )
            .await
            .map_err(|err| format!("Could not store the device metadata: {err}"))?;
        Ok(())
    }

    async fn set_device_tags(&self, address: &str, tags: &str) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not store the device metadata: {err}"))?;
        client
            .execute(
                "update shc_paired_devices set tags = $2 where address = $1",
                &[&address, &tags],
            )
            .await
            .map_err(|err| format!("Could not store the device metadata: {err}"))?;
        Ok(())
    }

    async fn forget_device(&self, address: &str) -> Result<bool, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not delete the device: {err}"))?;
        let deleted = client
            .execute(
                "delete from shc_paired_devices where address = $1",
                &[&address],
            )
            .await
            .map_err(|err| format!("Could not delete the device: {err}"))?;
        Ok(deleted > 0)
    }

    async fn device_meta(&self) -> Result<Vec<(String, DeviceMeta)>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the device metadata: {err}"))?;
        let rows = client
            .query(
                "select address, name, location, device_type, tags from shc_paired_devices
                 where coalesce(name, location, device_type, tags) is not null",
                &[],
            )
            .await
            .map_err(|err| format!("Could not read the device metadata: {err}"))?;
        Ok(rows
            .into_iter()
            .map(|row| {
                (
                    row.get("address"),
                    DeviceMeta {
                        name: row.get("name"),
                        location: row.get("location"),
                        device_type: row.get("device_type"),
                        tags: row.get("tags"),
                    },
                )
            })
            .collect())
    }

    async fn home_setup(&self) -> Result<Option<String>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the home setup: {err}"))?;
        let row = client
            .query_opt("select setup from shc_home_setup", &[])
            .await
            .map_err(|err| format!("Could not read the home setup: {err}"))?;
        Ok(row.map(|row| row.get("setup")))
    }

    async fn save_home_setup(&self, setup: &str) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not store the home setup: {err}"))?;
        client
            .execute(
                "insert into shc_home_setup (setup) values ($1)
                 on conflict (only_one) do update set setup = excluded.setup",
                &[&setup],
            )
            .await
            .map_err(|err| format!("Could not store the home setup: {err}"))?;
        Ok(())
    }

    async fn save_location(&self, id: &str, name: &str, kind: &str) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not store the room: {err}"))?;
        client
            .execute(
                "insert into shc_locations (id, name, location_type) values ($1, $2, $3)
                 on conflict (id) do update set name = excluded.name, location_type = excluded.location_type",
                &[&id, &name, &kind],
            )
            .await
            .map_err(|err| format!("Could not store the room: {err}"))?;
        Ok(())
    }

    async fn locations(&self) -> Result<Vec<StoredLocation>, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not read the rooms: {err}"))?;
        let rows = client
            .query("select id, name, location_type from shc_locations", &[])
            .await
            .map_err(|err| format!("Could not read the rooms: {err}"))?;
        Ok(rows
            .into_iter()
            .map(|row| StoredLocation {
                id: row.get("id"),
                name: row.get("name"),
                kind: row.get("location_type"),
            })
            .collect())
    }

    async fn remove_location(&self, id: &str) -> Result<(), String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not delete the room: {err}"))?;
        client
            .execute("delete from shc_locations where id = $1", &[&id])
            .await
            .map_err(|err| format!("Could not delete the room: {err}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DeviceKeyRow, PostgresDeviceKeysRepository};

    /// A fresh schema per test, as the other Postgres tests do.
    async fn fresh() -> Database {
        let url = std::env::var("LIVISI_TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres:postgres@127.0.0.1:55002/postgres".to_string()
        });
        let schema = {
            use std::time::{SystemTime, UNIX_EPOCH};
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            format!("x_{nanos}_{}", std::process::id())
        };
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
        Database::from_config(config).unwrap()
    }

    #[tokio::test]
    async fn the_network_key_is_minted_once_and_then_kept() {
        let store = PostgresShcStore::new(fresh().await).await.unwrap();
        let first = [7u8; 16];
        let kept = store.network_key(&first).await.unwrap();
        assert_eq!(kept, first);
        // A later call with a different fresh key returns the one already stored.
        let later = store.network_key(&[9u8; 16]).await.unwrap();
        assert_eq!(later, first, "the network key must not change once minted");
    }

    #[tokio::test]
    async fn a_device_key_is_found_by_sgtin_or_is_absent() {
        let database = fresh().await;
        let keys = PostgresDeviceKeysRepository::new(database.clone())
            .await
            .unwrap();
        keys.put_all(&[DeviceKeyRow {
            serial_no: "SN-1".to_string(),
            sgtin: "3014F711A000000000000001".to_string(),
            key: "printed-key-1".to_string(),
        }])
        .await
        .unwrap();
        let store = PostgresShcStore::new(database).await.unwrap();

        assert_eq!(
            store
                .device_key("3014F711A000000000000001")
                .await
                .unwrap()
                .as_deref(),
            Some("printed-key-1")
        );
        assert_eq!(store.device_key("unknown-sgtin").await.unwrap(), None);
        // ...and it shows up in the full list the engine loads at startup.
        let all = store.device_keys().await.unwrap();
        assert!(all.contains(&(
            "3014F711A000000000000001".to_string(),
            "printed-key-1".to_string()
        )));
    }

    #[tokio::test]
    async fn a_pairing_is_remembered_updated_and_read_back() {
        let store = PostgresShcStore::new(fresh().await).await.unwrap();
        assert_eq!(store.pairing("16a947").await.unwrap(), None);

        store
            .remember_pairing("16a947", "sgtin-A", [0, 0, 0, 1], "PSS")
            .await
            .unwrap();
        assert_eq!(
            store.pairing("16a947").await.unwrap(),
            Some(Pairing {
                sgtin: "sgtin-A".to_string(),
                security_sequence: [0, 0, 0, 1],
            })
        );
        // The announced type is kept with the pairing.
        assert_eq!(
            store.device_meta().await.unwrap(),
            vec![(
                "16a947".to_string(),
                DeviceMeta {
                    name: None,
                    location: None,
                    device_type: Some("PSS".to_string()),
                    tags: None,
                }
            )]
        );

        // Re-pairing the same address replaces the sgtin and the sequence, and an empty type on the
        // repeat keeps the one already known.
        store
            .remember_pairing("16a947", "sgtin-B", [0, 0, 0, 9], "")
            .await
            .unwrap();
        assert_eq!(
            store.pairing("16a947").await.unwrap(),
            Some(Pairing {
                sgtin: "sgtin-B".to_string(),
                security_sequence: [0, 0, 0, 9],
            })
        );
        assert_eq!(
            store.device_meta().await.unwrap()[0]
                .1
                .device_type
                .as_deref(),
            Some("PSS")
        );
    }

    #[tokio::test]
    async fn a_devices_name_and_room_are_stored_and_read_back() {
        let store = PostgresShcStore::new(fresh().await).await.unwrap();
        store
            .remember_pairing("16a947", "sgtin-A", [0, 0, 0, 1], "")
            .await
            .unwrap();
        // A freshly paired device with no type and not added yet has no metadata.
        assert!(store.device_meta().await.unwrap().is_empty());

        store
            .set_device_meta("16a947", Some("Stehlampe"), Some("/location/room-1"))
            .await
            .unwrap();
        assert_eq!(
            store.device_meta().await.unwrap(),
            vec![(
                "16a947".to_string(),
                DeviceMeta {
                    name: Some("Stehlampe".to_string()),
                    location: Some("/location/room-1".to_string()),
                    device_type: None,
                    tags: None,
                }
            )]
        );
    }

    #[tokio::test]
    async fn a_forgotten_device_takes_everything_with_it() {
        let store = PostgresShcStore::new(fresh().await).await.unwrap();
        store
            .remember_pairing("16a947", "sgtin-A", [0, 0, 0, 1], "PSS")
            .await
            .unwrap();
        store
            .set_device_tags("16a947", r#"{"typeCategory":"TCLightId"}"#)
            .await
            .unwrap();
        let (_, meta) = store.device_meta().await.unwrap().remove(0);
        assert_eq!(
            meta.tags.as_deref(),
            Some(r#"{"typeCategory":"TCLightId"}"#)
        );

        assert!(store.forget_device("16a947").await.unwrap());
        assert_eq!(store.pairing("16a947").await.unwrap(), None);
        assert!(store.device_meta().await.unwrap().is_empty());
        assert!(!store.forget_device("16a947").await.unwrap());
    }

    #[tokio::test]
    async fn rooms_are_created_updated_read_back_and_deleted() {
        let store = PostgresShcStore::new(fresh().await).await.unwrap();
        assert!(store.locations().await.unwrap().is_empty());

        store
            .save_location("room-1", "Schlafzimmer", "Bedroom")
            .await
            .unwrap();
        assert_eq!(
            store.locations().await.unwrap(),
            vec![StoredLocation {
                id: "room-1".to_string(),
                name: "Schlafzimmer".to_string(),
                kind: "Bedroom".to_string(),
            }]
        );

        // Same id updates in place.
        store
            .save_location("room-1", "Gästezimmer", "Guestroom")
            .await
            .unwrap();
        let rooms = store.locations().await.unwrap();
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].name, "Gästezimmer");

        store.remove_location("room-1").await.unwrap();
        assert!(store.locations().await.unwrap().is_empty());
    }
}
