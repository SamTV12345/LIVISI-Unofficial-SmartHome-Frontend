use crate::client::ShcClient;
use livisi_home::domain::capability::*;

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
}
