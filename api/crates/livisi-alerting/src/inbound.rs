//! Events this context reacts to, read in its own terms.
//!
//! The registry publishes these; alerting only depends on the event contract
//! (type name and the JSON fields below), never on the publisher's code.
//! Unknown fields are ignored, so the publisher may add fields without
//! breaking this reader.

use livisi_events::Event;
use serde::{Deserialize, Serialize};

use crate::settings::SentryAlert;

/// A window/door contact opened or closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactChanged {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub location_name: Option<String>,
    pub is_open: bool,
    pub occurred_at: String,
}

impl Event for ContactChanged {
    const TYPE: &'static str = "registry.contact_changed";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

/// A device reported a low battery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryLow {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub location_name: Option<String>,
    pub occurred_at: String,
}

impl Event for BatteryLow {
    const TYPE: &'static str = "registry.battery_low";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

/// A smoke detector raised its alarm.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmokeAlarmRaised {
    pub device_id: String,
    pub device_name: String,
    #[serde(default)]
    pub location_name: Option<String>,
    pub occurred_at: String,
}

impl Event for SmokeAlarmRaised {
    const TYPE: &'static str = "registry.smoke_alarm_raised";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

fn location_suffix(location_name: &Option<String>) -> String {
    location_name
        .as_ref()
        .map(|name| format!(" in {}", name))
        .unwrap_or_default()
}

impl From<ContactChanged> for SentryAlert {
    fn from(event: ContactChanged) -> Self {
        Self {
            device_id: event.device_id,
            device_name: event.device_name,
            location_name: event.location_name,
            is_open: event.is_open,
            occurred_at: event.occurred_at,
            message: None,
        }
    }
}

impl From<BatteryLow> for SentryAlert {
    fn from(event: BatteryLow) -> Self {
        Self {
            message: Some(format!(
                "Batterie schwach: {}{} meldet um {} eine schwache Batterie.",
                event.device_name,
                location_suffix(&event.location_name),
                event.occurred_at
            )),
            device_id: event.device_id,
            device_name: event.device_name,
            location_name: event.location_name,
            is_open: true,
            occurred_at: event.occurred_at,
        }
    }
}

impl From<SmokeAlarmRaised> for SentryAlert {
    fn from(event: SmokeAlarmRaised) -> Self {
        Self {
            message: Some(format!(
                "Rauchalarm: {}{} hat um {} Rauch erkannt!",
                event.device_name,
                location_suffix(&event.location_name),
                event.occurred_at
            )),
            device_id: event.device_id,
            device_name: event.device_name,
            location_name: event.location_name,
            is_open: true,
            occurred_at: event.occurred_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_battery_is_reported_in_german_with_the_location() {
        let alert = SentryAlert::from(BatteryLow {
            device_id: "d".to_string(),
            device_name: "Front Door".to_string(),
            location_name: Some("Flur".to_string()),
            occurred_at: "2024-01-02T00:00:00Z".to_string(),
        });

        assert_eq!(
            alert.message.as_deref(),
            Some(
                "Batterie schwach: Front Door in Flur meldet um 2024-01-02T00:00:00Z eine schwache Batterie."
            )
        );
    }

    #[test]
    fn a_smoke_alarm_is_reported_without_a_location_suffix_when_there_is_none() {
        let alert = SentryAlert::from(SmokeAlarmRaised {
            device_id: "d".to_string(),
            device_name: "Rauchmelder Flur".to_string(),
            location_name: None,
            occurred_at: "2024-01-02T00:00:00Z".to_string(),
        });

        assert_eq!(
            alert.message.as_deref(),
            Some("Rauchalarm: Rauchmelder Flur hat um 2024-01-02T00:00:00Z Rauch erkannt!")
        );
    }

    #[test]
    fn a_contact_change_uses_the_default_text() {
        let alert = SentryAlert::from(ContactChanged {
            device_id: "d".to_string(),
            device_name: "Front Door".to_string(),
            location_name: None,
            is_open: false,
            occurred_at: "t".to_string(),
        });

        assert!(alert.message.is_none());
        assert!(!alert.is_open);
    }
}
