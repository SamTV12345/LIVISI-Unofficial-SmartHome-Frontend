use crate::client::ShcClient;
use livisi_home::domain::action::*;
use livisi_home::domain::livisi_response_type::{ErrorConstruct, LivisResponseType};

#[derive(Clone)]
pub struct Action {
    pub base_url: String,
    client: ShcClient,
}

impl Action {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/action"),
            client: client.clone(),
        }
    }
    pub async fn post_action(
        &self,
        action: ActionPost,
    ) -> Result<LivisResponseType<ActionPostResponse>, crate::api_lib::ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .post(self.base_url.clone())
            .json(&action)
            .send()
            .await?;
        let status = response.status();
        let text = response.text().await?;
        // A Livisi error has the same shape as an action result with every
        // field defaulted, so it must be recognised before the result is.
        if let Ok(error) = serde_json::from_str::<ErrorConstruct>(&text) {
            return Ok(LivisResponseType::Err(error));
        }
        if !status.is_success() {
            return Ok(LivisResponseType::Err(ErrorConstruct {
                errorcode: 5002,
                description: format!("The SHC answered the action with {status}: {text}"),
                messages: Vec::new(),
            }));
        }
        match serde_json::from_str::<ActionPostResponse>(&text) {
            Ok(parsed) => Ok(LivisResponseType::Ok(parsed)),
            Err(err) => {
                log::warn!(
                    "Could not parse action response (treating as accepted): {}",
                    err
                );
                Ok(LivisResponseType::Ok(ActionPostResponse::default()))
            }
        }
    }
}
