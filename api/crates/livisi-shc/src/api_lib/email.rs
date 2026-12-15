use crate::client::ShcClient;
use serde_derive::{Deserialize, Serialize};

#[derive(Clone)]
pub struct Email {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailResponse {
    pub result: String,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
pub struct EmailAPI {
    server_address: String,
    server_port_number: i32,
    email_username: String,
    email_password: String,
    recipient_list: Vec<String>,
    notifications_device_unreachable: bool,
    notification_device_low_battery: bool,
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

    pub async fn update_email_settings(&self, email_data: &EmailAPI) -> u16 {
        let api_client = self.client.http();
        let response = api_client
            .put(self.base_url.clone() + "/settings")
            .json(&email_data)
            .send()
            .await
            .unwrap();

        response.status().as_u16()
    }

    pub async fn test_email(&self) -> EmailResponse {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + "/test")
            .send()
            .await
            .unwrap();
        crate::api_lib::parse_json::<EmailResponse>(response)
            .await
            .unwrap()
    }
}
