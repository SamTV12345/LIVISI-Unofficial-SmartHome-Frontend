use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Deserialize, Serialize, Clone)]
pub struct MessageRead {
    pub read: bool,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct MessageResponse {
    pub id: String,
    pub r#type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    pub namespace: Option<String>,
    pub timestamp: String,
    pub read: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<MessageProperties>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MessageProperties {
    pub device_location: Option<String>,
    pub device_name: Option<String>,
    pub device_serial: Option<String>,
    pub namespace: Option<String>,
    pub requester_info: Option<String>,
    pub shc_remote_reboot_reason: Option<String>,
    pub read: Option<bool>,
    pub change_reason: Option<String>,
    pub expires_after_minutes: Option<i32>,
    pub timestamp: Option<String>,
    /// Captures message-specific properties not modelled above (product/app
    /// install messages: productType, productVersion, appName, appVersion,
    /// product, ...) so they reach the frontend instead of being dropped.
    #[serde(flatten, default)]
    pub extra: HashMap<String, Value>,
}
