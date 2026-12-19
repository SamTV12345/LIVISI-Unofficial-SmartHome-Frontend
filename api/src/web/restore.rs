//! The restore of a controller from the saved configuration, as REST.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use livisi_restore::domain::{Plan, Status};
use livisi_restore::{Progress, RestoreError};
use serde_json::{Value, json};

use crate::application::AppState;

/// The controller stops looking for devices on its own after a while; the gateway does not leave the
/// search on for longer than this.
const SEARCH_LIMIT: Duration = Duration::from_secs(30 * 60);

fn devices_of(plan: &Plan) -> Vec<Value> {
    plan.entries
        .iter()
        .map(|entry| {
            let reason = match &entry.status {
                Status::Failed(reason) => Some(reason.clone()),
                _ => None,
            };
            json!({
                "serial": entry.serial,
                "type": entry.kind,
                "name": entry.name,
                "room": entry.room_name,
                "status": entry.status.name(),
                "reason": reason,
            })
        })
        .collect()
}

fn scenarios_of(plan: &Plan) -> Vec<Value> {
    plan.scenarios
        .iter()
        .map(|entry| {
            let reason = match &entry.status {
                Status::Failed(reason) => Some(reason.clone()),
                _ => None,
            };
            json!({
                "name": entry.name,
                "status": entry.status.name(),
                "reason": reason,
            })
        })
        .collect()
}

fn progress_json(id: Option<u64>, running: bool, plan: &Plan) -> Value {
    json!({
        "id": id,
        "running": running,
        "open": plan.open(),
        "devices": devices_of(plan),
        "scenarios": scenarios_of(plan),
    })
}

fn error(error: RestoreError) -> Response {
    let (status, code) = match &error {
        RestoreError::NothingSaved => (StatusCode::NOT_FOUND, "NOTHING_SAVED"),
        RestoreError::NothingToRestore => (StatusCode::CONFLICT, "NOTHING_TO_RESTORE"),
        RestoreError::AlreadyRunning => (StatusCode::CONFLICT, "ALREADY_RUNNING"),
        RestoreError::Failed(_) => (StatusCode::BAD_GATEWAY, "UPSTREAM_FAILED"),
    };
    (
        status,
        Json(json!({ "error": error.to_string(), "code": code })),
    )
        .into_response()
}

fn progress_response(progress: &Progress) -> Response {
    Json(progress_json(
        Some(progress.id),
        progress.running,
        &progress.plan,
    ))
    .into_response()
}

/// The running restore or the last one; before any, what a restore would do (changes nothing).
pub(crate) async fn get_restore(State(state): State<AppState>) -> Response {
    if let Some(progress) = state.restore.progress() {
        return progress_response(&progress);
    }
    match state.restore.plan().await {
        Ok(plan) => Json(progress_json(None, false, &plan)).into_response(),
        Err(failure) => error(failure),
    }
}

pub(crate) async fn start_restore(State(state): State<AppState>) -> Response {
    match state.restore.start().await {
        Ok(progress) => {
            let restore = state.restore.clone();
            let id = progress.id;
            tokio::spawn(async move {
                tokio::time::sleep(SEARCH_LIMIT).await;
                if let Err(failure) = restore.stop_if_running(id).await {
                    log::warn!("Could not end the restore after its time: {failure}");
                }
            });
            progress_response(&progress)
        }
        Err(failure) => error(failure),
    }
}

pub(crate) async fn stop_restore(State(state): State<AppState>) -> Response {
    match state.restore.stop().await {
        Ok(Some(progress)) => progress_response(&progress),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "no restore has run", "code": "NOTHING_RUNNING" })),
        )
            .into_response(),
        Err(failure) => error(failure),
    }
}
