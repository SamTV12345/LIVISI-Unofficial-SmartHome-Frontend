use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use livisi_infrastructure::Database;

use crate::provider::{self, SendError};
use crate::repository::SettingsRepository;
use crate::settings::{SentryAlert, SentrySettings};

#[derive(Clone)]
pub struct AlertingService {
    repository: SettingsRepository,
    settings: Arc<RwLock<SentrySettings>>,
    client: reqwest::Client,
}

impl AlertingService {
    pub async fn new(database: Database) -> Result<Self, String> {
        let repository = SettingsRepository::new(database).await?;
        let settings = repository.load().await?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|err| format!("Could not build the HTTP client: {}", err))?;

        Ok(Self {
            repository,
            settings: Arc::new(RwLock::new(settings)),
            client,
        })
    }

    pub fn get_settings(&self) -> SentrySettings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub async fn update_settings(
        &self,
        settings: SentrySettings,
    ) -> Result<SentrySettings, String> {
        settings.validate_for_save()?;
        self.repository.save(&settings).await?;

        self.settings
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&settings);

        Ok(settings)
    }

    /// Notifies about `alert` when sentry mode is on and watches the device.
    /// Not watching, or a provider that is not configured properly, is not an
    /// error: there is nothing to retry.
    pub async fn notify(&self, alert: &SentryAlert) -> Result<(), SendError> {
        let settings = self.get_settings();
        if !settings.enabled || !settings.monitors_device(&alert.device_id) {
            return Ok(());
        }

        if let Err(err) = settings.validate_for_send() {
            log::warn!(
                "Skipping sentry notification because provider configuration is invalid: {}",
                err
            );
            return Ok(());
        }

        provider::send(&self.client, &settings.provider, alert).await
    }

    pub async fn test_notification(&self) -> Result<(), String> {
        let settings = self.get_settings();
        settings.validate_for_send()?;

        let alert = SentryAlert {
            device_id: "test-device".to_string(),
            device_name: "Front Door".to_string(),
            location_name: Some("Entrance".to_string()),
            is_open: true,
            occurred_at: chrono::Utc::now().to_rfc3339(),
            message: None,
        };

        provider::send(&self.client, &settings.provider, &alert)
            .await
            .map_err(|err| err.to_string())
    }
}
