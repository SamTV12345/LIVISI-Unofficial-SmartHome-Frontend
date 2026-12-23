use serde::Deserialize;
use serde::Serialize;

/// One local access token the SHC has issued to a local client (app, gateway).
/// Returned by `GET /localtoken`. This is the SHC's own local-access mechanism
/// and is unrelated to any external identity provider (e.g. the gateway's own
/// Keycloak login).
#[derive(Default, Serialize, Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LocalTokenResponse {
    pub id: String,
    pub client_id: String,
    pub permissions: String,
    pub status: String,
}
