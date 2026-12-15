//! Alerting bounded context ("sentry mode").
//!
//! Owns the notification settings (which devices are watched, whether to
//! notify through Telegram or a webhook) and sends the notifications. It
//! never gets called by other contexts: it reacts to the registry's events
//! (see [`inbound`]) through the handlers in [`handlers`]. A notification
//! that cannot be delivered is retried by the event bus.

pub mod handlers;
pub mod inbound;
pub mod provider;
pub mod repository;
pub mod service;
pub mod settings;

pub use handlers::subscribe;
pub use provider::SendError;
pub use service::AlertingService;
pub use settings::{
    NotificationProviderConfig, SentryAlert, SentrySettings, TelegramProviderConfig,
    WebhookProviderConfig,
};
