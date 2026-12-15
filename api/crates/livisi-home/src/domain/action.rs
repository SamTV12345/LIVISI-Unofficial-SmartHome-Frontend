use crate::domain::interaction::ValueItem;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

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
