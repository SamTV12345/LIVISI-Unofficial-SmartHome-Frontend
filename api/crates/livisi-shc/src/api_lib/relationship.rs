use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::relationship::*;

#[derive(Clone)]
pub struct Relationship {
    pub base_url: String,
    client: ShcClient,
}

impl Relationship {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/relationship"),
            client: client.clone(),
        }
    }

    pub async fn get_relationship(&self) -> Result<Vec<RelationshipResponse>, ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<RelationshipResponse>>(response).await
    }
}
