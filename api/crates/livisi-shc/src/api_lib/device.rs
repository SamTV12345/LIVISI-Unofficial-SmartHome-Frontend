use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::device::*;
use serde_json::Value;

#[derive(Clone)]
pub struct Device {
    pub base_url: String,
    client: ShcClient,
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

    pub async fn update_device(&self, id: String, device: Value) -> Result<Value, String> {
        let response = self
            .client
            .http()
            .put(self.base_url.clone() + "/" + &id)
            .json(&device)
            .send()
            .await
            .map_err(|err| format!("Could not update device: {}", err))?;
        Self::json_or_error("Device update", response).await
    }

    pub async fn create_device(&self, device: Value) -> Result<Value, String> {
        let response = self
            .client
            .http()
            .post(self.base_url.clone())
            .json(&device)
            .send()
            .await
            .map_err(|err| format!("Could not add device: {}", err))?;
        Self::json_or_error("Adding the device", response).await
    }

    pub async fn delete_device(&self, id: String) -> Result<Value, String> {
        let response = self
            .client
            .http()
            .delete(self.base_url.clone() + "/" + &id)
            .send()
            .await
            .map_err(|err| format!("Could not delete device: {}", err))?;
        Self::json_or_error("Device deletion", response).await
    }

    /// The controller answers with the device (or nothing); an error status is an error.
    async fn json_or_error(what: &str, response: reqwest::Response) -> Result<Value, String> {
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| format!("Could not read the answer of {what}: {err}"))?;
        if !status.is_success() {
            return Err(format!("{what} failed with status {status}: {text}"));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str::<Value>(&text)
            .map_err(|err| format!("Could not parse the answer of {what}: {err}"))
    }
}
