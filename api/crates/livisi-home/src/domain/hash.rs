use serde::Deserialize;
use serde::Serialize;

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HashResponse {
    pub hash: String,
}
