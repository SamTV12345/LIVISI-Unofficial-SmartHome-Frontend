use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct SentrySettings {
    pub enabled: bool,
    #[serde(default)]
    pub monitored_device_ids: Vec<String>,
    #[serde(default)]
    pub provider: NotificationProviderConfig,
}

impl SentrySettings {
    pub fn validate_for_save(&self) -> Result<(), String> {
        if self.enabled {
            self.provider.validate()?;
        }
        Ok(())
    }

    pub fn validate_for_send(&self) -> Result<(), String> {
        self.provider.validate()
    }

    pub(crate) fn monitors_device(&self, device_id: &str) -> bool {
        self.monitored_device_ids.is_empty()
            || self
                .monitored_device_ids
                .iter()
                .any(|configured_device_id| configured_device_id == device_id)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationProviderConfig {
    Telegram(TelegramProviderConfig),
    Webhook(WebhookProviderConfig),
}

impl Default for NotificationProviderConfig {
    fn default() -> Self {
        Self::Telegram(TelegramProviderConfig::default())
    }
}

impl NotificationProviderConfig {
    fn validate(&self) -> Result<(), String> {
        match self {
            NotificationProviderConfig::Telegram(config) => {
                if config.bot_token.trim().is_empty() {
                    return Err("Telegram bot token is required.".to_string());
                }
                if config.chat_id.trim().is_empty() {
                    return Err("Telegram chat id is required.".to_string());
                }
                Ok(())
            }
            NotificationProviderConfig::Webhook(config) => {
                if config.url.trim().is_empty() {
                    return Err("Webhook URL is required.".to_string());
                }
                Ok(())
            }
        }
    }

    pub(crate) fn provider_name(&self) -> &'static str {
        match self {
            NotificationProviderConfig::Telegram(_) => "telegram",
            NotificationProviderConfig::Webhook(_) => "webhook",
        }
    }
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct TelegramProviderConfig {
    pub bot_token: String,
    pub chat_id: String,
    pub message_thread_id: Option<i64>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct WebhookProviderConfig {
    pub url: String,
    pub bearer_token: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SentryAlert {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub is_open: bool,
    pub occurred_at: String,
    /// Optional pre-built notification text (e.g. smoke alarm / low battery).
    /// When absent the default open/close text is used.
    #[serde(default)]
    pub message: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentry_settings_allow_disabled_empty_provider() {
        let settings = SentrySettings::default();
        assert!(settings.validate_for_save().is_ok());
    }

    #[test]
    fn enabled_telegram_requires_credentials() {
        let settings = SentrySettings {
            enabled: true,
            monitored_device_ids: Vec::new(),
            provider: NotificationProviderConfig::Telegram(TelegramProviderConfig::default()),
        };

        assert!(settings.validate_for_save().is_err());
    }

    #[test]
    fn an_empty_watch_list_monitors_every_device() {
        let mut settings = SentrySettings::default();
        assert!(settings.monitors_device("anything"));

        settings.monitored_device_ids = vec!["door".to_string()];
        assert!(settings.monitors_device("door"));
        assert!(!settings.monitors_device("window"));
    }
}
