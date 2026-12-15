use crate::client::ShcClient;
use livisi_home::domain::status::*;

#[derive(Clone)]
pub struct Status {
    base_url: String,
    client: ShcClient,
}

impl Status {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/status"),
            client: client.clone(),
        }
    }
    pub async fn get_status(&self) -> Result<StatusResponse, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<StatusResponse>(response).await
    }
}
