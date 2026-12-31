use crate::domain::capability::CapValueType;
use crate::domain::interaction::FieldValue;
use crate::domain::location::LocationResponse;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceResponse(pub Vec<DevicePost>);

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStateResponse(Vec<DeviceState>);

impl DeviceStateResponse {
    /// The ids of the devices that the controller says it cannot reach.
    pub fn unreachable(&self) -> impl Iterator<Item = &str> {
        let is_unreachable = |device: &&DeviceState| {
            let value = match device.state.get("isReachable") {
                Some(CapValueType::CapValueItem(item)) => item.value.as_ref(),
                Some(CapValueType::CapabilityInnerVal(inner)) => inner.value.value.as_ref(),
                None => None,
            };
            matches!(value, Some(FieldValue::BooleanValue(false)))
        };
        self.0
            .iter()
            .filter(is_unreachable)
            .map(|device| device.id.trim_start_matches("/device/"))
    }
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DevicePost {
    pub manufacturer: String,
    pub r#type: String,
    pub version: String,
    pub product: String,
    pub serial_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config: Option<DeviceConfig>,
    pub volatile: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Value>,
    // Only required in the location
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_data: Option<LocationResponse>,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceState {
    pub id: String,
    /// The SHC sends `null` for devices without state.
    #[serde(default, deserialize_with = "null_as_empty")]
    pub state: HashMap<String, CapValueType>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activity_log_active: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub friendly_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_of_acceptance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_of_discovery: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub underlying_device_ids: Option<String>,
    pub paired_since: Option<String>,
    /// Fields this gateway does not know, like the time zone of the controller; a write sends them
    /// back unchanged.
    #[serde(flatten)]
    pub other: serde_json::Map<String, Value>,
}

fn null_as_empty<'de, D>(deserializer: D) -> Result<HashMap<String, CapValueType>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(
        <Option<HashMap<String, CapValueType>> as serde::Deserialize>::deserialize(deserializer)?
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_the_gateway_does_not_know_survives_a_write() {
        let config = r#"{"name":"SHC","pairedSince":null,"timeZone":"W. Europe Standard Time"}"#;
        let read: DeviceConfig = serde_json::from_str(config).unwrap();
        assert_eq!(serde_json::to_string(&read).unwrap(), config);
    }
}
