use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::application::AppState;
use crate::receiver::ReceiverView;
use crate::shc_protocol::ArmOutcome;

#[derive(Serialize)]
pub(crate) struct ReceiverAnswer {
    /// Missing while the port for it is not open (`RADIO_PORT`).
    receiver: Option<ReceiverView>,
}

pub async fn get_receiver(State(state): State<AppState>) -> Json<ReceiverAnswer> {
    Json(ReceiverAnswer {
        receiver: state.receiver.as_ref().map(|receiver| receiver.view()),
    })
}

/// Ask the gateway to pair a device: it is armed for that device, then the user
/// factory-resets it and it is paired when it announces itself.
#[derive(Deserialize)]
pub(crate) struct PairRequest {
    /// The device's SGTIN, exactly as it appears in the key list.
    sgtin: String,
}

pub async fn pair_device(
    State(state): State<AppState>,
    Json(request): Json<PairRequest>,
) -> Response {
    let Some(receiver) = state.receiver.as_ref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "No radio receiver is connected.",
        )
            .into_response();
    };
    match receiver.arm_inclusion(request.sgtin.trim()).await {
        ArmOutcome::Armed => (
            StatusCode::OK,
            "Armed. Factory-reset the device now to pair it.",
        )
            .into_response(),
        ArmOutcome::UnknownDevice => (
            StatusCode::NOT_FOUND,
            "No key is on file for a device with that SGTIN.",
        )
            .into_response(),
        ArmOutcome::NotReady => {
            (StatusCode::CONFLICT, "The gateway cannot pair right now.").into_response()
        }
    }
}
