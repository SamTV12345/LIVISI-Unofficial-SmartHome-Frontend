use crate::client::ShcClient;
use livisi_home::domain::user_storage::*;

#[derive(Clone)]
pub struct UserStorage {
    pub base_url: String,
    client: ShcClient,
}

impl UserStorage {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/userstorage"),
            client: client.clone(),
        }
    }

    pub async fn get_user_storage(&self) -> Result<UserStorageResponse, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await?;

        crate::api_lib::parse_json::<UserStorageResponse>(response).await
    }
}
