use crate::api_lib::ApiError;
use crate::client::ShcClient;
use serde_derive::{Deserialize, Serialize};

use crate::api_lib::livisi_response_type::LivisResponseType;

#[derive(Clone)]
pub struct USBService {
    base_url: String,
    client: ShcClient,
    usb_status: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct USBStatus {
    pub external_storage: bool,
}

impl USBService {
    pub fn new(client: &ShcClient) -> Self {
        USBService {
            base_url: client.url("/unmount"),
            client: client.clone(),
            usb_status: client.url("/usb_storage"),
        }
    }

    pub async fn unmount_usb_storage(&self) -> Result<(), ApiError> {
        let api_client = self.client.http();

        api_client
            .get(self.base_url.clone())
            .send()
            .await?
            .text()
            .await?;
        Ok(())
    }

    pub async fn get_usb_status(
        &self,
    ) -> Result<LivisResponseType<USBStatus>, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.usb_status.clone()).send().await?;

        crate::api_lib::parse_json::<LivisResponseType<USBStatus>>(response).await
    }
}
