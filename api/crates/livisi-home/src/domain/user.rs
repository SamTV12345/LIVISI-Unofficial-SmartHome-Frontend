use serde::Deserialize;
use serde::Serialize;

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UserResponse {
    pub account_name: String,
    pub password: String,
    pub tenant_id: String,
    pub data: UserData,
}

#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UserData {
    latest_ta_c_accepted: bool,
}
