use crate::client::ShcClient;
use livisi_home::domain::capability::*;
use serde_json::{Value, json};

#[derive(Clone)]
pub struct Capability {
    pub base_url: String,
    client: ShcClient,
    pub server_url: String,
}

impl Capability {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            server_url: client.base_url().to_string(),
            base_url: client.url("/capability"),
            client: client.clone(),
        }
    }

    pub async fn get_historic_data(
        &self,
        path: &str,
    ) -> Result<Vec<CapabilityTempData>, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.server_url.clone() + path)
            .send()
            .await?;

        crate::api_lib::parse_json::<Vec<CapabilityTempData>>(response).await
    }

    pub async fn get_capabilities(&self) -> Result<CapabilityResponse, crate::api_lib::ApiError> {
        let api_client = self.client.http();

        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<CapabilityResponse>(response).await
    }

    pub async fn get_all_capability_states(
        &self,
    ) -> Result<CapabilityStateResponse, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/states")
            .send()
            .await?;

        crate::api_lib::parse_json::<CapabilityStateResponse>(response).await
    }

    /// Gives a capability a new display name. The controller wants the whole entity back, so it is
    /// read first and only its name is changed.
    pub async fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        let url = format!("{}/{id}", self.base_url);
        let api_client = self.client.http();
        let response = api_client
            .get(&url)
            .send()
            .await
            .map_err(|err| format!("Could not read capability {id}: {err}"))?;
        let status = response.status();
        let mut capability: Value = response
            .json()
            .await
            .map_err(|err| format!("Could not read capability {id}: {err}"))?;
        if !status.is_success() {
            return Err(format!(
                "Reading capability {id} failed with status {status}"
            ));
        }
        let fields = capability
            .as_object_mut()
            .ok_or_else(|| format!("Capability {id} is not an object"))?;
        let config = fields.entry("config").or_insert_with(|| json!({}));
        match config.as_object_mut() {
            Some(config) => {
                config.insert("name".into(), json!(name));
            }
            None => *config = json!({ "name": name }),
        }
        let response = api_client
            .put(&url)
            .json(&capability)
            .send()
            .await
            .map_err(|err| format!("Could not rename capability {id}: {err}"))?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let text = response.text().await.unwrap_or_default();
        Err(format!(
            "Renaming capability {id} failed with status {status}: {text}"
        ))
    }
}
