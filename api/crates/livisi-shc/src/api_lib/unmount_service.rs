use crate::api_lib::{ApiError, accepted};
use crate::client::ShcClient;
use livisi_home::domain::livisi_response_type::LivisResponseType;
use livisi_home::domain::unmount_service::*;

#[derive(Clone)]
pub struct USBService {
    base_url: String,
    client: ShcClient,
    usb_status: String,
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

        let response = api_client.get(self.base_url.clone()).send().await?;
        accepted("Unmounting the USB storage", response).await?;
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
