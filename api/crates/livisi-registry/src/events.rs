//! Events the registry publishes (its published language).
//!
//! Other contexts read them with their own types, so the field names and
//! type strings here are a contract: add fields freely, but rename or
//! remove one only with a new event version.

use livisi_events::{Event, EventBus, EventBusError};
use serde::{Deserialize, Serialize};

/// A window/door contact opened or closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContactChanged {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub is_open: bool,
    /// The SHC's timestamp of the change.
    pub occurred_at: String,
}

impl Event for ContactChanged {
    const TYPE: &'static str = "registry.contact_changed";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

/// A device reported a low battery (only when it was not low before).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryLow {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub occurred_at: String,
}

impl Event for BatteryLow {
    const TYPE: &'static str = "registry.battery_low";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

/// A smoke detector raised its alarm (only when it was not alarming before).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmokeAlarmRaised {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub occurred_at: String,
}

impl Event for SmokeAlarmRaised {
    const TYPE: &'static str = "registry.smoke_alarm_raised";

    fn aggregate_id(&self) -> String {
        self.device_id.clone()
    }
}

/// The registry was refreshed from the SHC. `device_count` tells whether the
/// refresh brought a usable configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigRefreshed {
    pub device_count: usize,
}

impl Event for ConfigRefreshed {
    const TYPE: &'static str = "registry.config_refreshed";

    fn aggregate_id(&self) -> String {
        "config".to_string()
    }
}

/// What applying one SHC event to the registry can cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryEvent {
    ContactChanged(ContactChanged),
    BatteryLow(BatteryLow),
    SmokeAlarmRaised(SmokeAlarmRaised),
}

impl RegistryEvent {
    pub async fn publish(&self, bus: &EventBus) -> Result<(), EventBusError> {
        match self {
            Self::ContactChanged(event) => bus.publish(event).await,
            Self::BatteryLow(event) => bus.publish(event).await,
            Self::SmokeAlarmRaised(event) => bus.publish(event).await,
        }
    }
}
