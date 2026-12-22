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

/// What the readiness probe needs from the home, copied out so the
/// lock is not held while the response is built.
struct ReadinessState {
    status_loaded: bool,
    devices_loaded: bool,
    locations_loaded: bool,
    user_storage_loaded: bool,
    email_loaded: bool,
}

/// Open to everybody, so it tells whether the home is loaded but nothing about what is in it.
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

    let snapshot = state.home.read(|data| ReadinessState {
        status_loaded: data.status.is_some(),
        devices_loaded: !data.devices.is_empty(),
        locations_loaded: !data.locations.is_empty(),
        user_storage_loaded: data.user_storage.is_some(),
        email_loaded: data.email.is_some(),
    });

    let has_core_state = snapshot.status_loaded
        || snapshot.devices_loaded
        || snapshot.locations_loaded
        || snapshot.user_storage_loaded
        || snapshot.email_loaded;

    let payload = json!({
        "status": if has_core_state { "ready" } else { "not_ready" },
        "probe": "readiness",
        "timestamp": Utc::now().to_rfc3339(),
        "checks": {
            "statusLoaded": snapshot.status_loaded,
            "devicesLoaded": snapshot.devices_loaded,
            "locationsLoaded": snapshot.locations_loaded,
            "userStorageLoaded": snapshot.user_storage_loaded,
            "emailLoaded": snapshot.email_loaded
        }
    });

    if has_core_state {
        (StatusCode::OK, Json(payload)).into_response()
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, Json(payload)).into_response()
    }
}
