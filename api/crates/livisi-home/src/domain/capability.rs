use crate::domain::interaction::FieldValue;
use serde::Deserialize;
use serde::Serialize;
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
#[serde(rename_all = "camelCase")]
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
#[serde(rename_all = "camelCase")]
pub struct CapValueItem {
    pub value: Option<FieldValue>,
    pub last_changed: String,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityTempData {
    event_type: String,
    event_time: String,
    data_name: String,
    data_value: String,
    entity_id: String,
}
