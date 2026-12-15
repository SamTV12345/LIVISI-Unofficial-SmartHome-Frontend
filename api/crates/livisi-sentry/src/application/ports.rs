use async_trait::async_trait;

use crate::domain::{NotificationProviderConfig, SentryAlert, SentrySettings};

/// Why a notification could not be sent, and whether trying again can help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError {
    /// The provider could not be reached or is struggling (network error,
    /// 5xx, 429): the same notification may well go through later.
    Retryable(String),
    /// The provider refused it (bad token, bad request): sending it again
    /// would fail the same way.
    Permanent(String),
}

impl SendError {
    pub fn message(&self) -> &str {
        match self {
            Self::Retryable(message) | Self::Permanent(message) => message,
        }
    }
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

/// Delivers a notification through a provider (Telegram, a webhook, ...).
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn send(
        &self,
        provider: &NotificationProviderConfig,
        alert: &SentryAlert,
    ) -> Result<(), SendError>;
}

/// Keeps the sentry settings across restarts.
#[async_trait]
pub trait SettingsRepository: Send + Sync {
    /// The saved settings; the defaults, saved, when there are none yet.
    async fn load(&self) -> Result<SentrySettings, String>;
    async fn save(&self, settings: &SentrySettings) -> Result<(), String>;
}
