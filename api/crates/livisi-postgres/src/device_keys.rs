use livisi_infrastructure::Database;

/// One row of the key list: a device's SGTIN, its serial number and the key printed for it.
pub struct DeviceKeyRow {
    pub serial_no: String,
    pub sgtin: String,
    pub key: String,
}

/// Written by hand so that a row in a log or a failed assertion never shows its key.
impl std::fmt::Debug for DeviceKeyRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceKeyRow")
            .field("serial_no", &self.serial_no)
            .field("sgtin", &self.sgtin)
            .field("key", &"<hidden>")
            .finish()
    }
}

/// Keeps the device keys the user uploads, one row per serial number, in Postgres.
#[derive(Clone)]
pub struct PostgresDeviceKeysRepository {
    database: Database,
}

impl PostgresDeviceKeysRepository {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists device_keys (
                    serial_no text primary key,
                    sgtin text not null,
                    key text not null,
                    stored_at timestamptz not null default now()
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create device_keys table: {}", err))?;
        Ok(Self { database })
    }

    /// Stores all rows in one statement: a device that is already stored gets the new values.
    pub async fn put_all(&self, rows: &[DeviceKeyRow]) -> Result<(), String> {
        let serials: Vec<&str> = rows.iter().map(|row| row.serial_no.as_str()).collect();
        let sgtins: Vec<&str> = rows.iter().map(|row| row.sgtin.as_str()).collect();
        let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        self.database
            .client()
            .await
            .map_err(|err| format!("Could not store the device keys: {}", err))?
            .execute(
                "
                insert into device_keys (serial_no, sgtin, key)
                select * from unnest($1::text[], $2::text[], $3::text[])
                on conflict (serial_no) do update
                    set sgtin = excluded.sgtin, key = excluded.key, stored_at = now()
                ",
                &[&serials, &sgtins, &keys],
            )
            .await
            .map_err(|err| format!("Could not store the device keys: {}", err))?;
        Ok(())
    }

    pub async fn all(&self) -> Result<Vec<DeviceKeyRow>, String> {
        let rows = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load the device keys: {}", err))?
            .query(
                "select serial_no, sgtin, key from device_keys order by serial_no",
                &[],
            )
            .await
            .map_err(|err| format!("Could not load the device keys: {}", err))?;
        Ok(rows
            .into_iter()
            .map(|row| DeviceKeyRow {
                serial_no: row.get("serial_no"),
                sgtin: row.get("sgtin"),
                key: row.get("key"),
            })
            .collect())
    }
}
