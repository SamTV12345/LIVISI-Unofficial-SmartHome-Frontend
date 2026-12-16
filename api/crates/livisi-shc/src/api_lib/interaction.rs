use crate::api_lib::ApiError;
use crate::client::ShcClient;
use livisi_home::domain::interaction::*;
use serde_json::{Value, json};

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
    ) -> Result<Value, String> {
        let api_client = self.client.http();

        let response = api_client
            .put(self.base_url.clone() + "/" + &id)
            .json(&interaction_data)
            .send()
            .await
            .map_err(|err| format!("Could not update interaction: {}", err))?;

        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| format!("Could not read interaction update response: {}", err))?;

        if !status.is_success() {
            return Err(format!(
                "Interaction update failed with status {}: {}",
                status, text
            ));
        }

        serde_json::from_str::<Value>(&text)
            .map_err(|err| format!("Could not parse interaction update response JSON: {}", err))
    }

    /// Creates a scenario; the controller answers with it, including its id.
    pub async fn create_interaction(&self, interaction_data: Value) -> Result<Value, String> {
        let response = self
            .client
            .http()
            .post(self.base_url.clone())
            .json(&interaction_data)
            .send()
            .await
            .map_err(|err| format!("Could not create interaction: {}", err))?;
        Self::json_or_error("Interaction creation", response).await
    }

    pub async fn delete_interaction(&self, id: String) -> Result<Value, String> {
        let response = self
            .client
            .http()
            .delete(self.base_url.clone() + "/" + &id)
            .send()
            .await
            .map_err(|err| format!("Could not delete interaction: {}", err))?;
        Self::json_or_error("Interaction deletion", response).await
    }

    /// The controller answers with the scenario (or nothing); an error status is an error.
    async fn json_or_error(what: &str, response: reqwest::Response) -> Result<Value, String> {
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| format!("Could not read the answer of {what}: {err}"))?;
        if !status.is_success() {
            return Err(format!("{what} failed with status {status}: {text}"));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str::<Value>(&text)
            .map_err(|err| format!("Could not parse the answer of {what}: {err}"))
    }

    pub async fn trigger_interaction(&self, id: String) -> Result<Value, String> {
        let api_client = self.client.http();

        let mut errors: Vec<String> = Vec::new();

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

        Err(errors.join(" | "))
    }
}
