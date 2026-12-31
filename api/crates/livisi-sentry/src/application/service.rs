use std::sync::{Arc, PoisonError, RwLock};

use crate::application::ports::{Notifier, SendError, SettingsRepository};
use crate::domain::{SentryAlert, SentrySettings};

/// The use cases of sentry mode.
#[derive(Clone)]
pub struct SentryService {
    repository: Arc<dyn SettingsRepository>,
    notifier: Arc<dyn Notifier>,
    settings: Arc<RwLock<SentrySettings>>,
}

impl SentryService {
    pub async fn new(
        repository: Arc<dyn SettingsRepository>,
        notifier: Arc<dyn Notifier>,
    ) -> Result<Self, String> {
        let settings = repository.load().await?;
        Ok(Self {
            repository,
            notifier,
            settings: Arc::new(RwLock::new(settings)),
        })
    }

    pub fn settings(&self) -> SentrySettings {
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

    /// Notifies about a contact when sentry mode is on and watches it.
    /// Not watching, or a provider that is not configured properly, is not an
    /// error: there is nothing to retry.
    pub async fn notify_about_contact(&self, alert: &SentryAlert) -> Result<(), SendError> {
        if !self.settings().monitors_device(&alert.device_id) {
            return Ok(());
        }
        self.notify_always(alert).await
    }

    /// Notifies whichever contacts are watched. The choice of contacts says nothing about smoke, a
    /// low battery or the gateway itself.
    pub async fn notify_always(&self, alert: &SentryAlert) -> Result<(), SendError> {
        if !self.settings().enabled {
            return Ok(());
        }
        self.notify_unarmed(alert).await
    }

    /// Notifies also while sentry mode is off, if there is a way to: for what is wrong with the
    /// home at any time.
    pub async fn notify_unarmed(&self, alert: &SentryAlert) -> Result<(), SendError> {
        let settings = self.settings();
        if let Err(err) = settings.validate_for_send() {
            log::warn!(
                "Skipping sentry notification because provider configuration is invalid: {}",
                err
            );
            return Ok(());
        }
        self.notifier.send(&settings.provider, alert).await
    }

    pub async fn test_notification(&self) -> Result<(), String> {
        let settings = self.settings();
        settings.validate_for_send()?;
        let alert = SentryAlert {
            device_id: "test-device".to_string(),
            device_name: "Front Door".to_string(),
            location_name: Some("Entrance".to_string()),
            is_open: true,
            occurred_at: chrono::Utc::now().to_rfc3339(),
            message: None,
        };
        self.notifier
            .send(&settings.provider, &alert)
            .await
            .map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;
    use crate::domain::{NotificationProviderConfig, WebhookProviderConfig};

    #[derive(Default)]
    struct Memory(Mutex<Option<SentrySettings>>);

    #[async_trait]
    impl SettingsRepository for Memory {
        async fn load(&self) -> Result<SentrySettings, String> {
            Ok(self.0.lock().unwrap().clone().unwrap_or_default())
        }
        async fn save(&self, settings: &SentrySettings) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(settings.clone());
            Ok(())
        }
    }

    #[derive(Default)]
    struct Recorder(Mutex<Vec<String>>);

    #[async_trait]
    impl Notifier for Recorder {
        async fn send(
            &self,
            _provider: &NotificationProviderConfig,
            alert: &SentryAlert,
        ) -> Result<(), SendError> {
            self.0.lock().unwrap().push(alert.device_id.clone());
            Ok(())
        }
    }

    fn alert(device: &str) -> SentryAlert {
        SentryAlert {
            device_id: device.to_string(),
            device_name: "Tür".to_string(),
            location_name: None,
            is_open: true,
            occurred_at: "t".to_string(),
            message: None,
        }
    }

    fn enabled(devices: &[&str]) -> SentrySettings {
        SentrySettings {
            enabled: true,
            monitored_device_ids: devices.iter().map(|d| d.to_string()).collect(),
            provider: NotificationProviderConfig::Webhook(WebhookProviderConfig {
                url: "http://hook".to_string(),
                bearer_token: String::new(),
            }),
        }
    }

    async fn service(settings: SentrySettings) -> (SentryService, Arc<Recorder>) {
        let repository = Arc::new(Memory::default());
        repository.save(&settings).await.unwrap();
        let notifier = Arc::new(Recorder::default());
        let service = SentryService::new(repository, notifier.clone())
            .await
            .unwrap();
        (service, notifier)
    }

    #[tokio::test]
    async fn nothing_is_sent_while_sentry_mode_is_off() {
        let (service, notifier) = service(SentrySettings::default()).await;
        service.notify_about_contact(&alert("door")).await.unwrap();
        assert!(notifier.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn only_watched_contacts_are_reported() {
        let (service, notifier) = service(enabled(&["door"])).await;
        service
            .notify_about_contact(&alert("window"))
            .await
            .unwrap();
        service.notify_about_contact(&alert("door")).await.unwrap();
        assert_eq!(*notifier.0.lock().unwrap(), vec!["door".to_string()]);
    }

    #[tokio::test]
    async fn smoke_and_trouble_are_reported_whatever_contacts_are_watched() {
        let (service, notifier) = service(enabled(&["door"])).await;
        service
            .notify_always(&alert("smoke detector"))
            .await
            .unwrap();
        assert_eq!(notifier.0.lock().unwrap().len(), 1);

        let (service, notifier) = self::service(SentrySettings::default()).await;
        service.notify_always(&alert("")).await.unwrap();
        assert!(notifier.0.lock().unwrap().is_empty(), "sentry mode is off");
    }

    #[tokio::test]
    async fn trouble_with_the_home_is_told_also_while_sentry_mode_is_off() {
        let mut settings = enabled(&[]);
        settings.enabled = false;
        let (service, notifier) = service(settings).await;
        service.notify_unarmed(&alert("")).await.unwrap();
        assert_eq!(notifier.0.lock().unwrap().len(), 1);
        let (service, _) = self::service(SentrySettings::default()).await;
        assert!(service.notify_unarmed(&alert("")).await.is_ok());
    }

    #[tokio::test]
    async fn an_incomplete_provider_is_skipped_not_retried() {
        let mut settings = enabled(&[]);
        settings.provider = NotificationProviderConfig::Webhook(WebhookProviderConfig::default());
        let (service, notifier) = service(settings).await;
        assert!(service.notify_about_contact(&alert("door")).await.is_ok());
        assert!(notifier.0.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn settings_are_checked_before_they_are_saved_and_then_kept() {
        let (service, _) = service(SentrySettings::default()).await;
        let mut bad = enabled(&[]);
        bad.provider = NotificationProviderConfig::Webhook(WebhookProviderConfig::default());
        assert!(service.update_settings(bad).await.is_err());
        assert!(!service.settings().enabled);

        service.update_settings(enabled(&["door"])).await.unwrap();
        assert!(service.settings().enabled);
    }

    #[tokio::test]
    async fn the_test_notification_needs_a_usable_provider() {
        let (service, notifier) = service(SentrySettings::default()).await;
        assert!(service.test_notification().await.is_err());
        let (service, notifier2) = self::service(enabled(&[])).await;
        service.test_notification().await.unwrap();
        assert_eq!(notifier2.0.lock().unwrap().len(), 1);
        assert!(notifier.0.lock().unwrap().is_empty());
    }
}
