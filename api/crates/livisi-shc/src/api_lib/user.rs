use crate::api_lib::ApiError;
use crate::client::ShcClient;
use serde_derive::Deserialize;
use serde_derive::Serialize;

#[derive(Clone)]
pub struct User {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UserResponse {
    pub account_name: String,
    pub password: String,
    pub tenant_id: String,
    pub data: UserData,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UserData {
    latest_ta_c_accepted: bool,
}

impl User {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/user"),
            client: client.clone(),
        }
    }

    pub async fn get_users(&self) -> Result<UserResponse, ApiError> {
        let api_client = self.client.http();

        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<UserResponse>(response).await
    }
}
