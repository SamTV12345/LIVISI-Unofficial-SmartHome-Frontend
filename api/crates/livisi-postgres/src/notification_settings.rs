use livisi_infrastructure::Database;

use async_trait::async_trait;
use livisi_notifications::application::NotificationStore;
use livisi_notifications::domain::Notifications;

const DEFAULT_NOTIFICATION_SETTINGS_ID: &str = "default";

/// Keeps the messages, the devices that get them and the SMS account as one JSON document.
#[derive(Clone)]
pub struct PostgresNotificationStore {
    database: Database,
}

impl PostgresNotificationStore {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists notification_settings (
                    id text primary key,
                    config jsonb not null,
                    updated_at timestamptz not null default now()
                );
                ",
            )
            .await
            .map_err(|err| format!("Could not create notification_settings table: {}", err))?;

        Ok(Self { database })
    }

    async fn load_settings(&self) -> Result<Notifications, String> {
        let client = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load notification settings: {}", err))?;
        let row = client
            .query_opt(
                "select config from notification_settings where id = $1",
                &[&DEFAULT_NOTIFICATION_SETTINGS_ID],
            )
            .await
            .map_err(|err| format!("Could not load notification settings: {}", err))?;

        if let Some(row) = row {
            let value: serde_json::Value = row.get("config");
            return serde_json::from_value::<Notifications>(value)
                .map_err(|err| format!("Could not deserialize notification settings: {}", err));
        }

        Ok(Notifications::default())
    }

    async fn save_settings(&self, settings: &Notifications) -> Result<(), String> {
        let value = serde_json::to_value(settings)
            .map_err(|err| format!("Could not serialize notification settings: {}", err))?;

        self.database
            .client()
            .await
            .map_err(|err| format!("Could not save notification settings: {}", err))?
            .execute(
                "
                insert into notification_settings (id, config, updated_at)
                values ($1, $2, now())
                on conflict (id) do update
                set config = excluded.config,
                    updated_at = excluded.updated_at
                ",
                &[&DEFAULT_NOTIFICATION_SETTINGS_ID, &value],
            )
            .await
            .map_err(|err| format!("Could not save notification settings: {}", err))?;

        Ok(())
    }
}

#[async_trait]
impl NotificationStore for PostgresNotificationStore {
    async fn load(&self) -> Result<Notifications, String> {
        self.load_settings().await
    }

    async fn save(&self, settings: &Notifications) -> Result<(), String> {
        self.save_settings(settings).await
    }
}
