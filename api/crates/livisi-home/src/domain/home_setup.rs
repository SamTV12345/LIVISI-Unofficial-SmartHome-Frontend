use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupResponse {
    pub config: HomeSetupConfig,
    pub id: Option<String>,
    pub tags: Option<Value>,
}

#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct HomeSetupConfig {
    pub country: String,
    pub geo_location: String,
    pub household_type: String,
    pub living_area: i32,
    pub name: String,
    pub number_of_floors: i32,
    pub number_of_persons: i32,
    pub post_code: String,
    /// Fields this gateway does not know; a write sends them back unchanged.
    #[serde(flatten)]
    pub other: serde_json::Map<String, Value>,
}
