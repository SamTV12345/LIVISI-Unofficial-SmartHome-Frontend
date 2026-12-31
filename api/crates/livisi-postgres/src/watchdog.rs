use async_trait::async_trait;
use livisi_infrastructure::Database;
use livisi_watchdog::{Kept, WatchdogStore};

/// Keeps the settings of the watchdog and what it noticed as one JSON document.
#[derive(Clone)]
pub struct PostgresWatchdogStore {
    database: Database,
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("The watchdog in the database failed: {error}")
}

impl PostgresWatchdogStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(failed)?
            .batch_execute(
                "create table if not exists watchdog (
                    id boolean primary key default true check (id),
                    kept jsonb not null
                 );",
            )
            .await
            .map_err(failed)?;
        Ok(Self { database })
    }
}

#[async_trait]
impl WatchdogStore for PostgresWatchdogStore {
    async fn load(&self) -> Result<Kept, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query_opt("select kept from watchdog", &[])
            .await
            .map_err(failed)?;
        row.map_or_else(
            || Ok(Kept::default()),
            |row| serde_json::from_value(row.get("kept")).map_err(failed),
        )
    }

    async fn save(&self, kept: &Kept) -> Result<(), String> {
        let kept = serde_json::to_value(kept).map_err(failed)?;
        self.database
            .client()
            .await
            .map_err(failed)?
            .execute(
                "insert into watchdog (kept) values ($1)
                 on conflict (id) do update set kept = excluded.kept",
                &[&kept],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }
}
