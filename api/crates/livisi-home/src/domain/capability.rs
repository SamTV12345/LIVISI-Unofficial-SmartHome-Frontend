use crate::domain::interaction::FieldValue;
use serde::Deserialize;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::HashMap;

#[derive(Default, Serialize, Deserialize, Debug)]
pub struct CapabilityResponse(pub Vec<CapabilityInner>);

#[derive(Default, Serialize, Deserialize, Debug)]
pub struct CapabilityInner {
    pub id: String,
    pub r#type: String,
    pub device: String,
    pub config: CapabilityConfig,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct CapabilityConfig {
    pub activity_log_active: bool,
    pub name: String,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct CapabilityStateResponse(pub Vec<CapabilityStateInner>);

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityStateInner {
    pub id: String,
    pub state: Option<HashMap<String, CapValueType>>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CapabilityInnerVal {
    pub value: CapValueItem,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(untagged)]
pub enum CapValueType {
    CapabilityInnerVal(CapabilityInnerVal),
    CapValueItem(CapValueItem),
}

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase", try_from = "Map<String, Value>")]
pub struct CapValueItem {
    pub value: Option<FieldValue>,
    pub last_changed: String,
}

/// By way of a map, as serde would also read a list as the fields in their order.
impl TryFrom<Map<String, Value>> for CapValueItem {
    type Error = String;

    fn try_from(mut fields: Map<String, Value>) -> Result<Self, Self::Error> {
        let value = fields.remove("value").unwrap_or_default();
        Ok(Self {
            value: serde_json::from_value(value).map_err(|err| err.to_string())?,
            last_changed: fields
                .get("lastChanged")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        })
    }
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityTempData {
    pub event_type: String,
    pub event_time: String,
    pub data_name: String,
    pub data_value: String,
    pub entity_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_unusual_value_of_one_device_does_not_spoil_the_answer_for_all() {
        let answer = json!([
            {"id": "mower", "state": {
                "flags": {"value": ["RAIN"], "lastChanged": "2026-12-25T10:00:00Z"},
                "batteryLevel": {"value": 80}
            }},
            {"id": "plug", "state": {"onState": {"value": true, "lastChanged": "2026-12-25T10:00:00Z"}}}
        ]);
        let states: CapabilityStateResponse = serde_json::from_value(answer).unwrap();
        let back = serde_json::to_value(&states).unwrap();
        assert_eq!(back[0]["state"]["flags"]["value"], json!(["RAIN"]));
        assert_eq!(back[0]["state"]["batteryLevel"]["value"], 80);
        assert_eq!(back[1]["state"]["onState"]["value"], true);

        let capability = json!([{"id": "lock", "type": "DoorLock", "device": "/device/lock", "config": {"hasPin": true}}]);
        assert!(serde_json::from_value::<CapabilityResponse>(capability).is_ok());
    }
}
