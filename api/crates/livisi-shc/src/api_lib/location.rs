use crate::client::ShcClient;
use serde_derive::Deserialize;
use serde_derive::Serialize;
use std::collections::HashMap;

#[derive(Clone)]
pub struct Location {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocationResponse {
    pub config: LocationConfig,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<HashMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub devices: Option<Vec<String>>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocationConfig {
    pub name: String,
    pub r#type: String,
}

impl Location {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/location"),
            client: client.clone(),
        }
    }

    pub async fn update_location(
        &self,
        location_data: LocationResponse,
        location_id: String,
    ) -> LocationResponse {
        let api_client = self.client.http();
        let response = api_client
            .put(self.base_url.clone() + "/" + &location_id)
            .json(&location_data)
            .send()
            .await
            .unwrap();

        crate::api_lib::parse_json::<LocationResponse>(response)
            .await
            .unwrap()
    }

    pub async fn delete_location(&self, location_id: String) -> LocationResponse {
        let api_client = self.client.http();
        let response = api_client
            .delete(self.base_url.clone() + "/" + &location_id)
            .send()
            .await
            .unwrap();

        crate::api_lib::parse_json::<LocationResponse>(response)
            .await
            .unwrap()
    }

    pub async fn create_location(&self, location_data: LocationResponse) -> LocationResponse {
        let api_client = self.client.http();
        let response = api_client
            .post(self.base_url.clone())
            .json(&location_data)
            .send()
            .await
            .unwrap();

        crate::api_lib::parse_json::<LocationResponse>(response)
            .await
            .unwrap()
    }

    pub async fn get_locations(&self) -> Result<Vec<LocationResponse>, crate::api_lib::ApiError> {
        let api_client = self.client.http();

        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<LocationResponse>>(response).await
    }

    pub async fn get_location_by_id(&self, location_id: String) -> LocationResponse {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/" + &location_id)
            .send()
            .await
            .unwrap();

        crate::api_lib::parse_json::<LocationResponse>(response)
            .await
            .unwrap()
    }
}
