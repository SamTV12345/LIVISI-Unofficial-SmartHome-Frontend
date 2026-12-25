use livisi_home::application::ControllerError;
use livisi_home::domain::livisi_response_type::ErrorConstruct;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub mod action;
pub mod capability;
pub mod device;
pub mod email;
pub mod energy;
pub mod hash;
pub mod home;
pub mod image;
pub mod interaction;
pub mod local_token;
pub mod location;
pub mod message;
pub mod product;
pub mod relationship;
pub mod status;
pub mod unmount_service;
pub mod user;
pub mod user_storage;

/// Unified error for upstream LIVISI requests. reqwest 0.13 no longer exposes a
/// public constructor for decode errors, so we carry the serde error ourselves
/// instead of forcing every caller to depend on reqwest's error internals.
#[derive(Debug)]
pub enum ApiError {
    Transport(reqwest::Error),
    Decode(serde_json::Error),
    /// The controller answered with its error message.
    Refused(ErrorConstruct),
    /// An error status without the controller's error message, e.g. from its web server.
    Status(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Transport(e) => write!(f, "{e}"),
            ApiError::Decode(e) => write!(f, "{e}"),
            ApiError::Refused(e) => write!(f, "{e}"),
            ApiError::Status(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for ApiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ApiError::Transport(e) => Some(e),
            ApiError::Decode(e) => Some(e),
            ApiError::Refused(_) | ApiError::Status(_) => None,
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(e: reqwest::Error) -> Self {
        ApiError::Transport(e)
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(e: serde_json::Error) -> Self {
        ApiError::Decode(e)
    }
}

impl From<ApiError> for ControllerError {
    fn from(error: ApiError) -> Self {
        match error {
            ApiError::Refused(refusal) => refusal.into(),
            other => other.to_string().into(),
        }
    }
}

/// The text of the controller's answer to `what`; an error status is an error, with its reason.
pub(crate) async fn accepted(what: &str, response: reqwest::Response) -> Result<String, ApiError> {
    let status = response.status();
    let text = response.text().await?;
    if status.is_success() {
        return Ok(text);
    }
    Err(match serde_json::from_str::<ErrorConstruct>(&text) {
        Ok(refusal) => ApiError::Refused(refusal),
        Err(_) => ApiError::Status(format!("{what} failed with status {status}: {text}")),
    })
}

/// The entity the controller answers with (or nothing) after `what`.
pub(crate) async fn accepted_json(
    what: &str,
    response: reqwest::Response,
) -> Result<Value, ApiError> {
    let text = accepted(what, response).await?;
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_str(&text)?)
}

/// Parses a LIVISI SHC response as JSON, normalizing the SHC 1 ("Classic")
/// quirk of returning `[]` instead of `null` for missing objects — the same
/// workaround the openHAB livisismarthome binding applies in
/// `LivisiClient.normalizeResponseContent`.
pub(crate) async fn parse_json<T: DeserializeOwned>(
    response: reqwest::Response,
) -> Result<T, ApiError> {
    parse_text(&response.text().await?)
}

pub(crate) fn parse_text<T: DeserializeOwned>(text: &str) -> Result<T, ApiError> {
    // Only fall back to the quirk's workaround when the plain text does not
    // fit, so that legitimate empty arrays (`"messages": []`) stay arrays.
    match serde_json::from_str::<T>(text) {
        Ok(parsed) => Ok(parsed),
        Err(plain) => serde_json::from_str::<T>(&text.replace("[]", "null")).map_err(|_| {
            match serde_json::from_str::<ErrorConstruct>(text) {
                Ok(refusal) => ApiError::Refused(refusal),
                Err(_) => ApiError::from(plain),
            }
        }),
    }
}
