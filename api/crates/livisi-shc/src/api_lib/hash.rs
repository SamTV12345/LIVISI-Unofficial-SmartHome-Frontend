use crate::client::ShcClient;
use serde_derive::Deserialize;
use serde_derive::Serialize;

#[derive(Clone)]
pub struct Hash {
    pub base_url: String,
    client: ShcClient,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HashResponse {
    pub hash: String,
}

impl Hash {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            base_url: client.url("/product/hash"),
            client: client.clone(),
        }
    }

    pub async fn get_hash(&self) -> HashResponse {
        let api_client = self.client.http();
        let response = api_client
            .get(self.base_url.clone())
            .headers(self.client.auth_headers())
            .send()
            .await
            .unwrap();

        crate::api_lib::parse_json::<HashResponse>(response)
            .await
            .unwrap()
    }
}
