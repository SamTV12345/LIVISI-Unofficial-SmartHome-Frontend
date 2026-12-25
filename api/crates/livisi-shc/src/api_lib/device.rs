use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::device::*;
use reqwest::StatusCode;
use serde_json::{Map, Value, json};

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

    /// Changes a device. The controller wants its own document back, but the callers have the device
    /// as the gateway shows it: with additions, with empty fields and without unknown settings. So
    /// the document is read first, and only what may be changed is taken over into it.
    pub async fn update_device(&self, id: String, device: Value) -> Result<Value, String> {
        let device = with_changes(self.stored_device(&id).await?, device);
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

    /// The device with everything the controller stores about it; `None` when it does not have it yet.
    async fn stored_device(&self, id: &str) -> Result<Option<Value>, String> {
        let response = self
            .client
            .http()
            .get(format!("{}/{id}", self.base_url))
            .send()
            .await
            .map_err(|err| format!("Could not read device {id}: {err}"))?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        Self::json_or_error("Reading the device", response)
            .await
            .map(Some)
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

/// The stored document with the name and other settings, the tags, the room and the secrets of `changed`.
fn with_changes(stored: Option<Value>, mut changed: Value) -> Value {
    let Some(mut device) = stored else {
        return changed;
    };
    let (Some(fields), Some(changes)) = (device.as_object_mut(), changed.as_object_mut()) else {
        return changed;
    };
    for part in ["config", "tags", "volatile"] {
        let given = changes
            .remove(part)
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        let given: Map<String, Value> = given.into_iter().filter(|(_, v)| !v.is_null()).collect();
        if given.is_empty() {
            continue;
        }
        let slot = fields.entry(part).or_insert_with(|| json!({}));
        match slot.as_object_mut() {
            Some(slot) => slot.extend(given),
            None => *slot = Value::Object(given),
        }
    }
    if let Some(location) = changes.remove("location").filter(Value::is_string) {
        fields.insert("location".into(), location);
    }
    if fields.get("volatile").is_some_and(Value::is_null) {
        fields.remove("volatile");
    }
    device
}
