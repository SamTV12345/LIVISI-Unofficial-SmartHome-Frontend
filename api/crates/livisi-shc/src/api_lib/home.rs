use crate::api_lib::{ApiError, accepted, parse_text};
use crate::client::ShcClient;
use livisi_home::domain::home_setup::*;

#[derive(Clone)]
pub struct Home {
    pub base_url: String,
    client: ShcClient,
}

impl Home {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/home"),
            client: client.clone(),
        }
    }

    pub async fn get_home_setup(&self) -> Result<HomeSetupResponse, ApiError> {
        let api_client = self.client.http();

        let response = api_client
            .get(self.base_url.clone() + "/setup")
            .send()
            .await?;
        parse_text(&accepted("Reading the home setup", response).await?)
    }

    /// Writes the home setup.
    pub async fn update_home_setup(&self, setup: &HomeSetupResponse) -> Result<(), ApiError> {
        let response = self
            .client
            .http()
            .put(self.base_url.clone() + "/setup")
            .json(setup)
            .send()
            .await?;
        accepted("Writing the home setup", response).await?;
        Ok(())
    }
}
