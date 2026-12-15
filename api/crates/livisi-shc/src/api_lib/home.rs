use crate::client::ShcClient;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone)]
pub struct Home {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupResponse {
    pub config: HomeSetupConfig,
    pub id: Option<String>,
    pub tags: Option<Value>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupConfig {
    pub country: String,
    pub geo_location: String,
    pub household_type: String,
    pub living_area: i32,
    pub name: String,
    pub number_of_floors: i32,
    pub number_of_persons: i32,
    pub post_code: String,
}

impl Home {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/home"),
            client: client.clone(),
        }
    }

    pub async fn get_home_setup(&self) -> Result<HomeSetupResponse, String> {
        let api_client = self.client.http();

        let response = api_client
            .get(self.base_url.clone() + "/setup")
            .send()
            .await
            .map_err(|error| format!("Could not fetch /home/setup: {}", error))?;

        let status = response.status();
        if !status.is_success() {
            return Err(format!("/home/setup returned status {}", status));
        }

        crate::api_lib::parse_json::<HomeSetupResponse>(response)
            .await
            .map_err(|error| format!("Could not decode /home/setup response: {}", error))
    }
}
