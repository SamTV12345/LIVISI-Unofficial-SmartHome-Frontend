//! Inspection of the event bus: which deliveries are waiting, failing or dead,
//! and a way to put a failed one back in the queue.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use livisi_events::{DeliveryStatus, DeliveryView, EventBusError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::application::AppState;

const DEFAULT_LIMIT: i64 = 100;
const MAX_LIMIT: i64 = 500;

#[derive(Deserialize)]
pub(crate) struct DeliveriesQuery {
    status: Option<String>,
    limit: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeliveryDto {
    event_seq: i64,
    event_type: String,
    event_version: i32,
    aggregate_id: String,
    payload: Value,
    occurred_at: String,
    handler: String,
    status: String,
    attempts: i32,
    next_attempt_at: String,
    last_error: Option<String>,
}

impl From<DeliveryView> for DeliveryDto {
    fn from(view: DeliveryView) -> Self {
        Self {
            event_seq: view.event_seq,
            event_type: view.event_type,
            event_version: view.event_version,
            aggregate_id: view.aggregate_id,
            payload: view.payload,
            occurred_at: view.occurred_at.to_rfc3339(),
            handler: view.handler,
            status: view.status,
            attempts: view.attempts,
            next_attempt_at: view.next_attempt_at.to_rfc3339(),
            last_error: view.last_error,
        }
    }
}

fn failed(error: EventBusError) -> Response {
    log::error!("Event bus query failed: {}", error);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": "The event bus could not be queried." })),
    )
        .into_response()
}

pub(crate) async fn get_event_stats(State(state): State<AppState>) -> Response {
    match state.bus.stats().await {
        Ok(counts) => {
            let mut stats = serde_json::Map::new();
            for status in DeliveryStatus::ALL {
                stats.insert(status.as_str().to_string(), json!(0));
            }
            for (status, total) in counts {
                stats.insert(status.as_str().to_string(), json!(total));
            }
            Json(Value::Object(stats)).into_response()
        }
        Err(error) => failed(error),
    }
}

pub(crate) async fn get_event_deliveries(
    State(state): State<AppState>,
    Query(query): Query<DeliveriesQuery>,
) -> Response {
    let status = match query.status.as_deref() {
        None => None,
        Some(value) => match DeliveryStatus::parse(value) {
            Some(status) => Some(status),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": format!("Unknown status: {}", value) })),
                )
                    .into_response();
            }
        },
    };
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);

    match state.bus.deliveries(status, limit).await {
        Ok(views) => {
            Json(views.into_iter().map(DeliveryDto::from).collect::<Vec<_>>()).into_response()
        }
        Err(error) => failed(error),
    }
}

pub(crate) async fn retry_event_delivery(
    State(state): State<AppState>,
    Path((event_seq, handler)): Path<(i64, String)>,
) -> Response {
    match state.bus.retry(event_seq, &handler).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(EventBusError::NotRetryable { .. }) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "No failed or dead delivery to retry." })),
        )
            .into_response(),
        Err(error) => failed(error),
    }
}
