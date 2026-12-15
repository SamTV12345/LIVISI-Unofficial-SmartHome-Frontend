use crate::api_lib::ApiError;
use crate::client::ShcClient;
use reqwest::Response;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone)]
pub struct Message {
    pub base_url: String,
    client: ShcClient,
}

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

impl Message {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/message"),
            client: client.clone(),
        }
    }

    pub async fn get_messages(&self) -> Result<Vec<MessageResponse>, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<MessageResponse>>(response).await
    }

    pub async fn get_message_by_id(&self, message_id: String) -> Result<MessageResponse, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + &format!("/{}", message_id))
            .send()
            .await?;

        crate::api_lib::parse_json::<MessageResponse>(response).await
    }

    pub async fn delete_message_by_id(&self, message_id: String) -> Result<Response, ApiError> {
        let api_client = self.client.http();
        Ok(api_client
            .delete(self.base_url.clone() + &format!("/{}", message_id))
            .send()
            .await?)
    }

    pub async fn update_mesage_read(
        &self,
        message_id: String,
        read: MessageRead,
    ) -> Result<Response, ApiError> {
        let api_client = self.client.http();

        Ok(api_client
            .put(self.base_url.clone() + &format!("/{}", message_id))
            .json(&read)
            .send()
            .await?)
    }
}
