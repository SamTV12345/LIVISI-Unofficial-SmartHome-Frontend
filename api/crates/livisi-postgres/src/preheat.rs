use async_trait::async_trait;
use livisi_infrastructure::Database;
use livisi_preheat::{Kept, PreheatStore};

/// Keeps which rooms are heated early, and when that began last, as one JSON document.
#[derive(Clone)]
pub struct PostgresPreheatStore {
    database: Database,
}

fn failed(error: impl std::fmt::Display) -> String {
    format!("The preheating in the database failed: {error}")
}

impl PostgresPreheatStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(failed)?
            .batch_execute(
                "create table if not exists preheat (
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
impl PreheatStore for PostgresPreheatStore {
    async fn load(&self) -> Result<Kept, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(failed)?
            .query_opt("select kept from preheat", &[])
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
                "insert into preheat (kept) values ($1)
                 on conflict (id) do update set kept = excluded.kept",
                &[&kept],
            )
            .await
            .map_err(failed)?;
        Ok(())
    }
}
