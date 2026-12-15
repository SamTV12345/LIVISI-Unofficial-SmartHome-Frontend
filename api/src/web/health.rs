use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde_json::json;
use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::extract::State;

use crate::application::AppState;

static IS_SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

pub(crate) async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            log::error!("Could not install Ctrl+C handler: {}", err);
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(err) => {
                log::error!("Could not install SIGTERM handler: {}", err);
                pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    IS_SHUTTING_DOWN.store(true, Ordering::Relaxed);
    log::info!("Shutdown signal received. Draining in-flight HTTP requests.");
}

pub(crate) async fn liveness_probe() -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "status": "ok",
            "probe": "liveness",
            "timestamp": Utc::now().to_rfc3339()
        })),
    )
        .into_response()
}

/// What the readiness probe needs from the registry, copied out so the
/// lock is not held while the response is built.
struct ReadinessState {
    status_loaded: bool,
    devices: usize,
    locations: usize,
    user_storage_loaded: bool,
    email_loaded: bool,
    interactions: usize,
    messages: usize,
}

pub(crate) async fn readiness_probe(State(state): State<AppState>) -> Response {
    if IS_SHUTTING_DOWN.load(Ordering::Relaxed) {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "not_ready",
                "probe": "readiness",
                "reason": "shutting_down",
                "timestamp": Utc::now().to_rfc3339()
            })),
        )
            .into_response();
    }

    let snapshot = state.registry.read(|data| ReadinessState {
        status_loaded: data.status.is_some(),
        devices: data.devices.len(),
        locations: data.locations.len(),
        user_storage_loaded: data.user_storage.is_some(),
        email_loaded: data.email.is_some(),
        interactions: data.interactions.len(),
        messages: data.messages.len(),
    });

    let has_core_state = snapshot.status_loaded
        || snapshot.devices > 0
        || snapshot.locations > 0
        || snapshot.user_storage_loaded
        || snapshot.email_loaded;

    let payload = json!({
        "status": if has_core_state { "ready" } else { "not_ready" },
        "probe": "readiness",
        "timestamp": Utc::now().to_rfc3339(),
        "checks": {
            "statusLoaded": snapshot.status_loaded,
            "devicesLoaded": snapshot.devices > 0,
            "locationsLoaded": snapshot.locations > 0,
            "userStorageLoaded": snapshot.user_storage_loaded,
            "emailLoaded": snapshot.email_loaded
        },
        "counts": {
            "devices": snapshot.devices,
            "locations": snapshot.locations,
            "interactions": snapshot.interactions,
            "messages": snapshot.messages
        }
    });

    if has_core_state {
        (StatusCode::OK, Json(payload)).into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, Json(payload)).into_response()
    }
}
