use crate::api_lib::{ApiError, accepted};
use crate::client::ShcClient;
use livisi_home::domain::message::*;

#[derive(Clone)]
pub struct Message {
    pub base_url: String,
    client: ShcClient,
}

impl Message {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/message"),
            client: client.clone(),
        }
    }

    pub async fn get_messages(&self) -> Result<Vec<MessageResponse>, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<MessageResponse>>(response).await
    }

    pub async fn get_message_by_id(&self, message_id: String) -> Result<MessageResponse, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone() + &format!("/{}", message_id))
            .send()
            .await?;

        crate::api_lib::parse_json::<MessageResponse>(response).await
    }

    pub async fn delete_message_by_id(&self, message_id: String) -> Result<(), ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .delete(self.base_url.clone() + &format!("/{}", message_id))
            .send()
            .await?;
        accepted("Deleting the message", response).await?;
        Ok(())
    }

    pub async fn update_mesage_read(
        &self,
        message_id: String,
        read: MessageRead,
    ) -> Result<(), ApiError> {
        let api_client = self.client.http();

        let response = api_client
            .put(self.base_url.clone() + &format!("/{}", message_id))
            .json(&read)
            .send()
            .await?;
        accepted("Changing the message", response).await?;
        Ok(())
    }
}
