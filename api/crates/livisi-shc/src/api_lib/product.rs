use crate::api_lib::{ApiError, accepted};
use crate::client::ShcClient;
use serde_json::Value;

#[derive(Clone)]
pub struct Product {
    pub base_url: String,
    client: ShcClient,
}

impl Product {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/product"),
            client: client.clone(),
        }
    }

    pub async fn get_products(&self) -> Result<Value, ApiError> {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await?;
        crate::api_lib::parse_json::<Value>(response).await
    }

    /// Installs a driver (product) on the controller, like the original app: `GET /product/add/<type>`.
    pub async fn install_product(&self, product_type: &str) -> Result<Value, ApiError> {
        let response = self
            .client
            .http()
            .get(format!("{}/add/{}", self.base_url, product_type))
            .headers(self.client.auth_headers())
            .send()
            .await?;
        let text = accepted("Driver installation", response).await?;
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str::<Value>(&text).or(Ok(Value::String(text)))
    }
}
