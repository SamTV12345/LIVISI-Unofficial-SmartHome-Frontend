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

    /// Writes the home setup; returns the status the controller answered with.
    pub async fn update_home_setup(&self, setup: &HomeSetupResponse) -> Result<u16, String> {
        let response = self
            .client
            .http()
            .put(self.base_url.clone() + "/setup")
            .json(setup)
            .send()
            .await
            .map_err(|error| format!("Could not write /home/setup: {}", error))?;
        Ok(response.status().as_u16())
    }
}
