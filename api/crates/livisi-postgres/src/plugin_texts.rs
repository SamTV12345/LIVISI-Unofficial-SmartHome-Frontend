use livisi_infrastructure::Database;
use serde_json::Value;

const ROW_ID: &str = "default";

/// Keeps the message texts read from the plugins of the SHC, together with the hash of the
/// plugins they came from, as one JSON document in Postgres.
#[derive(Clone)]
pub struct PostgresPluginTextsRepository {
    database: Database,
}

impl PostgresPluginTextsRepository {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists plugin_texts (
                    id text primary key,
                    hash text not null,
                    templates jsonb not null,
                    updated_at timestamptz not null default now()
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create plugin_texts table: {}", err))?;
        Ok(Self { database })
    }

    /// The stored hash and texts, if there are any.
    pub async fn load(&self) -> Result<Option<(String, Value)>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load the plugin texts: {}", err))?
            .query_opt(
                "select hash, templates from plugin_texts where id = $1",
                &[&ROW_ID],
            )
            .await
            .map_err(|err| format!("Could not load the plugin texts: {}", err))?;
        Ok(row.map(|row| (row.get("hash"), row.get("templates"))))
    }

    pub async fn save(&self, hash: &str, templates: &Value) -> Result<(), String> {
        self.database
            .client()
            .await
            .map_err(|err| format!("Could not save the plugin texts: {}", err))?
            .execute(
                "
                insert into plugin_texts (id, hash, templates) values ($1, $2, $3)
                on conflict (id) do update
                    set hash = excluded.hash, templates = excluded.templates, updated_at = now()
                ",
                &[&ROW_ID, &hash, templates],
            )
            .await
            .map_err(|err| format!("Could not save the plugin texts: {}", err))?;
        Ok(())
    }
}
