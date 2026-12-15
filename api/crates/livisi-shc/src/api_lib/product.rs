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

    pub async fn get_products(&self) -> Value {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await
            .unwrap();
        crate::api_lib::parse_json::<Value>(response).await.unwrap()
    }
}
