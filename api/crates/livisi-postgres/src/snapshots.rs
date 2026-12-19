use async_trait::async_trait;
use livisi_infrastructure::Database;
use livisi_snapshots::SnapshotRepository;
use serde_json::Value;

/// Persists snapshots of the gateway's cached LIVISI configuration (devices,
/// capabilities, locations, interactions) as JSON in Postgres.
#[derive(Clone)]
pub struct PostgresSnapshotRepository {
    database: Database,
}

impl PostgresSnapshotRepository {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists config_snapshots (
                    id bigserial primary key,
                    captured_at timestamptz not null default now(),
                    config jsonb not null
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create config_snapshots table: {}", err))?;

        Ok(Self { database })
    }

    async fn save_snapshot(&self, config: &Value) -> Result<(), String> {
        self.database
            .client()
            .await
            .map_err(|err| format!("Could not save config snapshot: {}", err))?
            .execute(
                "insert into config_snapshots (config) values ($1)",
                &[config],
            )
            .await
            .map_err(|err| format!("Could not save config snapshot: {}", err))?;
        Ok(())
    }

    async fn load_latest_snapshot(&self) -> Result<Option<Value>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load config snapshot: {}", err))?
            .query_opt(
                "select config from config_snapshots order by id desc limit 1",
                &[],
            )
            .await
            .map_err(|err| format!("Could not load config snapshot: {}", err))?;
        Ok(row.map(|row| row.get("config")))
    }

    async fn load_richest_snapshot(&self) -> Result<Option<Value>, String> {
        let row = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load config snapshot: {}", err))?
            .query_opt(
                "select config from config_snapshots
                 order by case when jsonb_typeof(config->'devices') = 'object'
                               then (select count(*) from jsonb_object_keys(config->'devices'))
                               else 0 end desc,
                          id desc
                 limit 1",
                &[],
            )
            .await
            .map_err(|err| format!("Could not load config snapshot: {}", err))?;
        Ok(row.map(|row| row.get("config")))
    }
}

#[async_trait]
impl SnapshotRepository for PostgresSnapshotRepository {
    async fn save(&self, config: &Value) -> Result<(), String> {
        self.save_snapshot(config).await
    }

    async fn load_latest(&self) -> Result<Option<Value>, String> {
        self.load_latest_snapshot().await
    }

    async fn load_richest(&self) -> Result<Option<Value>, String> {
        self.load_richest_snapshot().await
    }
}
