//! What happens in the home, said in the home's own words (published language).
//!
//! Other contexts read these events with their own types, so the field names
//! are a contract: add fields freely, but rename or remove one only with a
//! new event version (see the contract test in the `api` crate).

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

/// A device reported a low battery (only when it was not low before).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryLow {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub occurred_at: String,
}

/// A smoke detector raised its alarm (only when it was not alarming before).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmokeAlarmRaised {
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub occurred_at: String,
}

/// The registry was refreshed from the SHC. `device_count` tells whether the
/// refresh brought a usable configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigRefreshed {
    pub device_count: usize,
}

/// What applying one SHC event to the registry can cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeEvent {
    ContactChanged(ContactChanged),
    BatteryLow(BatteryLow),
    SmokeAlarmRaised(SmokeAlarmRaised),
    /// The home was refreshed from the controller.
    ConfigRefreshed(ConfigRefreshed),
}
