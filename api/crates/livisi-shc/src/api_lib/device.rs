use crate::api_lib::ApiError;
use crate::api_lib::capability::CapValueType;
use crate::api_lib::location::LocationResponse;
use crate::client::ShcClient;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone)]
pub struct Device {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DeviceResponse(pub Vec<DevicePost>);

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStateResponse(Vec<DeviceState>);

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
}

impl Device {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/device"),
            client: client.clone(),
        }
    }
    pub async fn get_devices(&self) -> Result<DeviceResponse, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await?;
        crate::api_lib::parse_json::<DeviceResponse>(response).await
    }

    pub async fn get_all_device_states(&self) -> Result<DeviceStateResponse, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/states")
            .send()
            .await?;
        crate::api_lib::parse_json::<DeviceStateResponse>(response).await
    }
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
