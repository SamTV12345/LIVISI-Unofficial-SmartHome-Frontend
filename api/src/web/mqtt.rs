//! The connection to an MQTT broker.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use livisi_mqtt::Settings;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::application::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entered {
    host: String,
    port: u16,
    tls: bool,
    username: String,
    /// Without it the known one stays, as long as the host does.
    password: Option<String>,
}

fn shown(state: &AppState, settings: &Settings) -> Value {
    let status = state.mqtt.status();
    json!({
        "host": settings.host,
        "port": settings.port,
        "tls": settings.tls,
        "username": settings.username,
        "hasPassword": !settings.password.is_empty(),
        "connected": status.connected,
        "error": status.error,
    })
}

fn failed(error: String) -> Response {
    log::error!("The MQTT settings: {error}");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

pub(crate) async fn get_mqtt(State(state): State<AppState>) -> Response {
    match Settings::load(state.protocol_store.as_ref()).await {
        Ok(settings) => Json(shown(&state, &settings)).into_response(),
        Err(error) => failed(error),
    }
}

/// A host name or an address, not an URL.
fn is_host(host: &str) -> bool {
    !host.is_empty()
        && !host.contains(|c: char| c.is_whitespace() || matches!(c, '/' | '@' | '?' | '#'))
}

pub(crate) async fn put_mqtt(
    State(state): State<AppState>,
    Json(entered): Json<Entered>,
) -> Response {
    let host = entered.host.trim().to_owned();
    if !is_host(&host) || entered.port == 0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "The broker needs a host name or an address, and a port."})),
        )
            .into_response();
    }
    let store = state.protocol_store.as_ref();
    let known = match Settings::load(store).await {
        Ok(known) => known,
        Err(error) => return failed(error),
    };
    let settings = known.changed_to(
        Settings {
            host,
            port: entered.port,
            tls: entered.tls,
            username: entered.username,
            password: String::new(),
        },
        entered.password,
    );
    if let Err(error) = settings.save(store).await {
        return failed(error);
    }
    state.mqtt.settings_changed();
    Json(shown(&state, &settings)).into_response()
}
