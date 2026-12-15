use crate::client::ShcClient;
use std::collections::HashMap;

use crate::api_lib::interaction::ValueItem;
use crate::api_lib::livisi_response_type::{ErrorConstruct, LivisResponseType};
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone)]
pub struct Action {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug)]
pub struct ActionPost {
    pub r#type: String,
    pub id: String,
    pub namespace: String,
    pub target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<HashMap<String, ValueItem>>,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ActionPostResponse {
    #[serde(default)]
    pub r#type: String,
    #[serde(default)]
    pub namespace: String,
    #[serde(default)]
    pub desc: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub properties: Value,
    #[serde(default)]
    pub result_code: String,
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
