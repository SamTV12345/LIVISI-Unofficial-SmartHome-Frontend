use crate::api_lib::{ApiError, accepted_json};
use crate::client::ShcClient;
use livisi_home::domain::interaction::*;
use livisi_home::domain::livisi_response_type::ErrorConstruct;
use serde_json::{Value, json};

/// Unsupported request, entity not found, invalid action, unsupported action.
const UNKNOWN_WAY: [i32; 4] = [1007, 3000, 4000, 4003];

#[derive(Clone)]
pub struct Interaction {
    pub base_url: String,
    client: ShcClient,
}

impl Interaction {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/interaction"),
            client: client.clone(),
        }
    }

    pub async fn get_interaction(
        &self,
    ) -> Result<Vec<InteractionResponse>, crate::api_lib::ApiError> {
        let api_client = self.client.http();

        let response = api_client.get(self.base_url.clone()).send().await?;

        crate::api_lib::parse_json::<Vec<InteractionResponse>>(response).await
    }

    pub async fn get_interaction_by_id(&self, id: String) -> Result<InteractionResponse, ApiError> {
        let api_client = self.client.http();

        let response = api_client
            .get(self.base_url.clone() + "/" + &id)
            .send()
            .await?;

        crate::api_lib::parse_json::<InteractionResponse>(response).await
    }

    pub async fn update_interaction_by_id(
        &self,
        id: String,
        interaction_data: Value,
    ) -> Result<Value, ApiError> {
        let api_client = self.client.http();

        let response = api_client
            .put(self.base_url.clone() + "/" + &id)
            .json(&interaction_data)
            .send()
            .await?;
        accepted_json("Interaction update", response).await
    }

    /// Creates a scenario; the controller answers with it, including its id.
    pub async fn create_interaction(&self, interaction_data: Value) -> Result<Value, ApiError> {
        let response = self
            .client
            .http()
            .post(self.base_url.clone())
            .json(&interaction_data)
            .send()
            .await?;
        accepted_json("Interaction creation", response).await
    }

    pub async fn delete_interaction(&self, id: String) -> Result<Value, ApiError> {
        let response = self
            .client
            .http()
            .delete(self.base_url.clone() + "/" + &id)
            .send()
            .await?;
        accepted_json("Interaction deletion", response).await
    }

    pub async fn trigger_interaction(&self, id: String) -> Result<Value, ApiError> {
        let api_client = self.client.http();

        let mut errors: Vec<String> = Vec::new();
        let mut refusals: Vec<ErrorConstruct> = Vec::new();

        let direct_candidates = vec![
            self.base_url.clone() + "/" + &id + "/trigger",
            self.base_url.clone() + "/" + &id + "/execute",
        ];

        for endpoint in direct_candidates {
            match api_client.post(endpoint.clone()).send().await {
                Ok(response) => {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    if status.is_success() {
                        return Ok(serde_json::from_str::<Value>(&text).unwrap_or(json!({
                            "status": "ok",
                            "raw": text
                        })));
                    }
                    refusals.extend(serde_json::from_str::<ErrorConstruct>(&text));
                    errors.push(format!(
                        "POST {} failed with {}: {}",
                        endpoint, status, text
                    ));
                }
                Err(err) => {
                    errors.push(format!("POST {} failed: {}", endpoint, err));
                }
            }
        }

        let interaction_target = format!("/interaction/{}", id);
        let action_base = self
            .base_url
            .strip_suffix("/interaction")
            .unwrap_or(self.base_url.as_str())
            .trim_end_matches('/');
        let action_endpoint = format!("{}/action", action_base);
        let action_candidates = vec![
            json!({
                "id": id,
                "type": "Execute",
                "namespace": "core.Interaction",
                "target": interaction_target
            }),
            json!({
                "id": id,
                "type": "Execute",
                "namespace": "core.RWE",
                "target": interaction_target
            }),
            json!({
                "id": id,
                "type": "Trigger",
                "namespace": "core.Interaction",
                "target": interaction_target
            }),
            json!({
                "id": id,
                "type": "SetTrigger",
                "namespace": "core.Interaction",
                "target": interaction_target
            }),
        ];

        for payload in action_candidates {
            match api_client
                .post(action_endpoint.clone())
                .json(&payload)
                .send()
                .await
            {
                Ok(response) => {
                    let status = response.status();
                    let text = response.text().await.unwrap_or_default();
                    if status.is_success() {
                        return Ok(serde_json::from_str::<Value>(&text).unwrap_or(json!({
                            "status": "ok",
                            "raw": text
                        })));
                    }
                    refusals.extend(serde_json::from_str::<ErrorConstruct>(&text));
                    errors.push(format!(
                        "POST {} with payload {} failed with {}: {}",
                        action_endpoint, payload, status, text
                    ));
                }
                Err(err) => {
                    errors.push(format!(
                        "POST {} with payload {} failed: {}",
                        action_endpoint, payload, err
                    ));
                }
            }
        }

        // Most of the tries only show that the controller does not know that way; the first one that
        // was understood and refused has the reason.
        let reason = refusals
            .iter()
            .position(|refusal| !UNKNOWN_WAY.contains(&refusal.errorcode))
            .unwrap_or(0);
        if reason < refusals.len() {
            log::warn!("Could not trigger the interaction: {}", errors.join(" | "));
            return Err(ApiError::Refused(refusals.swap_remove(reason)));
        }
        Err(ApiError::Status(errors.join(" | ")))
    }
}
