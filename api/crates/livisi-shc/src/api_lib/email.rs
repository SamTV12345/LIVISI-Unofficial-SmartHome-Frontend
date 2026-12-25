use crate::api_lib::{ApiError, accepted};
use crate::client::ShcClient;
use livisi_home::domain::email::*;

#[derive(Clone)]
pub struct Email {
    pub base_url: String,
    client: ShcClient,
}

impl Email {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/email"),
            client: client.clone(),
        }
    }

    pub async fn get_email_settings(&self) -> Result<EmailAPI, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/settings")
            .send()
            .await?;

        crate::api_lib::parse_json::<EmailAPI>(response).await
    }

    pub async fn update_email_settings(&self, email_data: &EmailAPI) -> Result<(), ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .put(self.base_url.clone() + "/settings")
            .json(&email_data)
            .send()
            .await?;

        accepted("Saving the mail settings", response).await?;
        Ok(())
    }

    pub async fn test_email(&self) -> Result<EmailResponse, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/test")
            .send()
            .await?;
        crate::api_lib::parse_json::<EmailResponse>(response).await
    }
}
