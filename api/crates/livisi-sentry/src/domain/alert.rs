use serde::{Deserialize, Serialize};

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

impl SentryAlert {
    /// What the notification says: the alert's own text, or the default
    /// "opened/closed" sentence.
    pub fn text(&self) -> String {
        if let Some(message) = &self.message {
            return message.clone();
        }
        let action = if self.is_open { "opened" } else { "closed" };
        let location = self
            .location_name
            .as_ref()
            .map(|value| format!(" in {}", value))
            .unwrap_or_default();
        format!(
            "Sentry mode: {}{} was {} at {}.",
            self.device_name, location, action, self.occurred_at
        )
    }
}
