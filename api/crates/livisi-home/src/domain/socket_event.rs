use crate::domain::interaction::{FieldValue, InteractionResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug)]
pub struct SocketEvent {
    pub id: Option<String>,
    pub r#type: String,
    /// Optional: some events (e.g. a newly added device) omit this field.
    pub namespace: Option<String>,
    /// Optional: the SHC Classic (HW1) omits this field on websocket events.
    pub desc: Option<String>,
    pub class: Option<String>,
    pub source: String,
    pub timestamp: String,
    pub properties: Option<Properties>,
    pub context: Option<HashMap<String, FieldValue>>,
    pub data: Option<SocketData>,
    pub device: Option<String>,
    pub read: Option<bool>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(untagged)]
pub enum SocketData {
    ConfigVersion(ConfigVersion),
    DeviceUnreachable(Box<DeviceUnreachable>),
    Value(Value),
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceUnreachable {
    id: String,
    class: String,
    r#type: String,
    namespace: String,
    desc: String,
    source: String,
    timestamp: String,
    pub devices: Vec<String>,
    capabilities: Vec<String>,
    read: bool,
    state: bool,
    properties: HashMap<String, Value>,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ConfigVersion {
    pub config_version: i32,
    pub interactions: Vec<InteractionResponse>,
}

pub enum Source {
    Device,
    Capability,
    Location,
    User,
    System,
    Message,
}

impl SocketEvent {
    pub fn get_source(&self) -> Source {
        if self.source.starts_with("/device") {
            Source::Device
        } else if self.source.starts_with("/capability") {
            Source::Capability
        } else if self.source.starts_with("/location") {
            Source::Location
        } else if self.source.starts_with("/user") {
            Source::User
        } else if let Some(m) = self.class.clone() {
            if m == "message" {
                return Source::Message;
            }
            Source::System
        } else {
            Source::System
        }
    }

    pub fn get_id(&self) -> Option<String> {
        self.source.split("/").last().map(|s| s.to_string())
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(untagged)]
pub enum Properties {
    PointTemperature(PointTemperature),
    Temperature(Temperature),
    Threshold(Threshold),
    OnState(OnState),
    IsOpen(IsOpenState),
    ConfigVersion(PropertyConfigVersion),
    ZustandChange(ZustandChange),
    DeviceConfigurationState(DeviceConfigurationState),
    HeatingSetPoint(HeatingSetPoint),
    CPUUsage(CPUUSage),
    CPULoad(CPULoad),
    MemoryUsage(MemoryUsage),
    MemoryLoad(MemoryLoad),
    DiskUsage(DiskUsage),
    OperationStatus(OperationStatus),
    OSState(OSState),
    HumidityChange(HumidityChange),
    Reachable(Reachable),
    BatteryLow(BatteryLow),
    IsSmokeAlarm(IsSmokeAlarm),
    ChangeReason(ChangeReason),
    Value(Value),
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChangeReason {
    pub change_reason: String,
    pub expires_after_minutes: i32,
    pub module: String,
    pub requester_info: String,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Reachable {
    pub is_reachable: bool,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BatteryLow {
    pub is_battery_low: bool,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IsSmokeAlarm {
    pub is_smoke_alarm: bool,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct HumidityChange {
    pub humidity: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CPUUSage {
    pub cpu_usage: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CPULoad {
    #[serde(rename = "CPULoad")]
    pub cpu_load: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MemoryUsage {
    pub memory_usage: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MemoryLoad {
    pub memory_load: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    pub disk_usage: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OperationStatus {
    pub operation_status: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct OSState {
    #[serde(rename = "OSState")]
    pub os_state: String,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HeatingSetPoint {
    pub setpoint_temperature: f64,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConfigurationState {
    pub device_configuration_state: String,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ZustandChange {
    pub value: bool,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PropertyConfigVersion {
    pub config_version: i32,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PointTemperature {
    pub point_temperature: f64,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Temperature {
    pub temperature: f64,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Threshold {
    pub threshold: f64,
    pub status: String,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OnState {
    pub on_state: bool,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IsOpenState {
    pub is_open: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The SHC sends some events, such as a newly discovered device, without a `namespace`
    /// field; the websocket listener dropped the whole event when that field was required,
    /// so the gateway never learned about the new device until the next full refresh.
    #[test]
    fn an_event_without_a_namespace_still_parses() {
        let payload = r#"{
            "type": "DeviceAdded",
            "source": "/device/abc123",
            "timestamp": "2026-12-19T20:39:10.000000Z",
            "device": "/device/abc123"
        }"#;

        let event: SocketEvent = serde_json::from_str(payload).expect("should parse");

        assert_eq!(event.namespace, None);
        assert_eq!(event.r#type, "DeviceAdded");
    }

    #[test]
    fn an_event_with_a_namespace_still_keeps_it() {
        let payload = r#"{
            "type": "StateChanged",
            "namespace": "core.RWE",
            "source": "/capability/cap-1",
            "timestamp": "2026-12-19T20:39:10.000000Z",
            "properties": {"isOpen": true}
        }"#;

        let event: SocketEvent = serde_json::from_str(payload).expect("should parse");

        assert_eq!(event.namespace.as_deref(), Some("core.RWE"));
    }
}
