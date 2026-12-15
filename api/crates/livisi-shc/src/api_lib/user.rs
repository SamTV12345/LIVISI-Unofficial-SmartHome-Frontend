use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::user::*;

#[derive(Clone)]
pub struct User {
    pub base_url: String,
    client: ShcClient,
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
