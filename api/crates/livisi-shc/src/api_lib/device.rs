use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::device::*;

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
}
