use livisi_infrastructure::Database;

use async_trait::async_trait;
use livisi_sentry::application::SettingsRepository;
use livisi_sentry::domain::SentrySettings;

const DEFAULT_SENTRY_SETTINGS_ID: &str = "default";

/// Persists the sentry settings as one JSON document in Postgres.
#[derive(Clone)]
pub struct PostgresSettingsRepository {
    database: Database,
}

impl PostgresSettingsRepository {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists sentry_settings (
                    id text primary key,
                    config jsonb not null,
                    updated_at timestamptz not null default now()
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create sentry_settings table: {}", err))?;

        Ok(Self { database })
    }

    async fn load_settings(&self) -> Result<SentrySettings, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load sentry settings: {}", err))?;
        let row = client
            .query_opt(
                "select config from sentry_settings where id = $1",
                &[&DEFAULT_SENTRY_SETTINGS_ID],
            )
            .await
            .map_err(|err| format!("Could not load sentry settings: {}", err))?;

        if let Some(row) = row {
            let value: serde_json::Value = row.get("config");
            return serde_json::from_value::<SentrySettings>(value)
                .map_err(|err| format!("Could not deserialize sentry settings: {}", err));
        }

        let settings = SentrySettings::default();
        self.save_settings(&settings).await?;
        Ok(settings)
    }

    async fn save_settings(&self, settings: &SentrySettings) -> Result<(), String> {
        let value = serde_json::to_value(settings)
            .map_err(|err| format!("Could not serialize sentry settings: {}", err))?;

        self.database
            .client()
            .await
            .map_err(|err| format!("Could not save sentry settings: {}", err))?
            .execute(
                "
                insert into sentry_settings (id, config, updated_at)
                values ($1, $2, now())
                on conflict (id) do update
                set config = excluded.config,
                    updated_at = excluded.updated_at
                ",
                &[&DEFAULT_SENTRY_SETTINGS_ID, &value],
            )
            .await
            .map_err(|err| format!("Could not save sentry settings: {}", err))?;

        Ok(())
    }
}

#[async_trait]
impl SettingsRepository for PostgresSettingsRepository {
    async fn load(&self) -> Result<SentrySettings, String> {
        self.load_settings().await
    }

    async fn save(&self, settings: &SentrySettings) -> Result<(), String> {
        self.save_settings(settings).await
    }
}
