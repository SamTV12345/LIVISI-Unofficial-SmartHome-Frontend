use serde::Deserialize;
use serde::Serialize;

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipResponse {
    pub serial_number: String,
    pub account_name: String,
    pub config: RelationshipConfig,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RelationshipConfig {
    pub permission: String,
    pub name: String,
}
