//! What the gateway recorded of the home.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;

use crate::application::AppState;
use crate::history::series_of;

#[derive(Deserialize)]
pub(crate) struct Asked {
    capability: String,
    property: String,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

pub(crate) async fn get_history(
    State(state): State<AppState>,
    Query(asked): Query<Asked>,
) -> Response {
    let Some(series) = series_of(&state.home, &asked.capability, &asked.property) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match state
        .history
        .course(&series, asked.start, asked.end, Utc::now())
        .await
    {
        Ok(points) => Json(
            points
                .iter()
                .map(|point| json!({"time": point.at, "value": point.value}))
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            log::error!("{error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
