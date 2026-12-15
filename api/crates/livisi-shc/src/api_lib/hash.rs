use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::hash::*;

#[derive(Clone)]
pub struct Hash {
    pub base_url: String,
    client: ShcClient,
}

impl Hash {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/product/hash"),
            client: client.clone(),
        }
    }

    pub async fn get_hash(&self) -> Result<HashResponse, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await?;

        crate::api_lib::parse_json::<HashResponse>(response).await
    }
}
