use crate::api_lib::ApiError;
use crate::client::ShcClient;
use serde_derive::Deserialize;
use serde_derive::Serialize;

#[derive(Clone)]
pub struct Relationship {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipResponse {
    pub serial_number: String,
    pub account_name: String,
    pub config: RelationshipConfig,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipConfig {
    pub permission: String,
    pub name: String,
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
