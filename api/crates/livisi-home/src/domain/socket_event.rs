use crate::domain::interaction::{FieldValue, InteractionResponse};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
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

    /// Whether it tells that something happened, and not how things are now. What such an event
    /// has with it (which button, how bright it was) is no state of the capability.
    pub fn is_occurrence(&self) -> bool {
        matches!(self.r#type.as_str(), "MotionDetected" | "ButtonPressed")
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
    MotionDetectedCount(MotionDetectedCount),
    Luminance(Luminance),
    WindowReduction(WindowReduction),
    OnOff(OnOff),
    Brightness(Brightness),
    ColorTemperature(ColorTemperature),
    Hue(Hue),
    Saturation(Saturation),
    ButtonPress(ButtonPress),
    LastButtonPress(LastButtonPress),
    Daylight(Daylight),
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

// From here to `Daylight`, an event with more in it than we know is not read as one of these:
// the surplus would be lost. It stays a `Value` and is noted down for us.

/// How often a motion detector has seen something.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionDetectedCount {
    pub motion_detected_count: Number,
}

/// The brightness around a motion detector, in percent.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Luminance {
    pub luminance: Number,
}

/// Whether the heating is turned down because a window is open.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowReduction {
    pub window_reduction_active: bool,
}

/// A Hue lamp, on or off.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OnOff {
    pub on_off: bool,
}

/// How bright a Hue lamp is, in percent.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Brightness {
    pub brightness: Number,
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ColorTemperature {
    pub color_temperature: Number,
}

/// The hue of a colour light (a Hue lamp), on the 0-360 colour wheel.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Hue {
    pub hue: Number,
}

/// How saturated a colour light's colour is, in percent.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Saturation {
    pub saturation: Number,
}

/// A button of a remote control or wall switch was pressed.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ButtonPress {
    pub index: Number,
    pub key_press_counter: Number,
    pub last_pressed_button_index: Number,
    /// `ShortPress`, for example.
    pub r#type: String,
}

/// What a remote control or wall switch remembers of the last press. A WSC2
/// wall switch reports only the counter; a BRC8 remote adds which button.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LastButtonPress {
    pub last_key_press_counter: Number,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_pressed_button_index: Option<Number>,
}

/// Sent at sunrise with the next sunrise, and at sunset with the next sunset.
#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Daylight {
    pub is_day: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_sunrise: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_sunset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_time_event: Option<String>,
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

    /// One event of each kind that a user's controller sent on 2026-12-22, with other ids.
    const FROM_A_CONTROLLER: [(&str, &str); 12] = [
        ("StateChanged", r#"{"motionDetectedCount":69}"#),
        ("StateChanged", r#"{"luminance":61}"#),
        ("MotionDetected", r#"{"luminance":61}"#),
        ("StateChanged", r#"{"windowReductionActive":true}"#),
        ("StateChanged", r#"{"onOff":false}"#),
        ("StateChanged", r#"{"brightness":50}"#),
        ("StateChanged", r#"{"colorTemperature":1}"#),
        ("StateChanged", r#"{"hue":30}"#),
        ("StateChanged", r#"{"saturation":193}"#),
        (
            "ButtonPressed",
            r#"{"index":4,"keyPressCounter":26,"lastPressedButtonIndex":4,"type":"ShortPress"}"#,
        ),
        (
            "StateChanged",
            r#"{"lastKeyPressCounter":26,"lastPressedButtonIndex":4}"#,
        ),
        // A WSC2 wall switch reports only the counter, without a button index.
        ("StateChanged", r#"{"lastKeyPressCounter":101}"#),
    ];
    const SUNRISE: &str = r#"{"isDay":true,"nextSunrise":"2026-12-23T07:32:15+00:00","nextTimeEvent":"2026-12-22T15:18:45+00:00"}"#;

    fn event(kind: &str, properties: &str) -> SocketEvent {
        let payload = format!(
            r#"{{"type":"{kind}","source":"/capability/c","timestamp":"t","context":{{"details":{{}}}},"properties":{properties}}}"#
        );
        serde_json::from_str(&payload).expect("should parse")
    }

    #[test]
    fn what_a_controller_sends_is_known_and_is_passed_on_unchanged() {
        let sunrise = ("StateChanged", SUNRISE);
        for (kind, properties) in FROM_A_CONTROLLER.into_iter().chain([sunrise]) {
            let read = event(kind, properties).properties.unwrap();
            assert!(!matches!(read, Properties::Value(_)), "{properties}");
            let sent: Value = serde_json::from_str(properties).unwrap();
            assert_eq!(serde_json::to_value(&read).unwrap(), sent);
        }
    }

    #[test]
    fn a_field_we_do_not_know_is_not_lost() {
        let properties = r#"{"brightness":50,"effect":"candle"}"#;
        let read = event("StateChanged", properties).properties.unwrap();
        assert!(matches!(read, Properties::Value(_)));
        assert!(matches!(
            event("StateChanged", "{}").properties,
            Some(Properties::Value(_))
        ));
    }
}
