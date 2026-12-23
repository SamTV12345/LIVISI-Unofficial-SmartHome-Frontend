use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::local_token::LocalTokenResponse;

#[derive(Clone)]
pub struct LocalToken {
    pub base_url: String,
    client: ShcClient,
}

impl LocalToken {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/localtoken"),
            client: client.clone(),
        }
    }

    pub async fn get_local_tokens(&self) -> Result<Vec<LocalTokenResponse>, ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<LocalTokenResponse>>(response).await
    }
}
