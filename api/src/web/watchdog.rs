//! What the watchdog noticed, and what it watches.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use livisi_watchdog::{Kept, Settings};
use serde_json::{Value, json};

use crate::application::AppState;

fn shown(kept: &Kept) -> Value {
    json!({"settings": kept.settings, "troubles": kept.open})
}

pub(crate) async fn get_watchdog(State(state): State<AppState>) -> Response {
    // Whoever looks wants to know how it is now, not how it was up to a minute ago.
    state.watchdog.check(Utc::now()).await;
    Json(shown(&state.watchdog.current().await)).into_response()
}

pub(crate) async fn put_watchdog(
    State(state): State<AppState>,
    Json(settings): Json<Settings>,
) -> Response {
    match state.watchdog.change_settings(settings).await {
        Ok(kept) => Json(shown(&kept)).into_response(),
        Err(error) => {
            log::error!("{error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
