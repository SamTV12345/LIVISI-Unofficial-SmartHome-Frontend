use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use crate::application::AppState;
use crate::receiver::ReceiverView;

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

/// Turn pairing mode on or off. In pairing mode the gateway listens for any of its
/// own devices' inclusion requests and pairs whichever one the user factory-resets
/// — no device to pick in advance.
#[derive(Deserialize)]
pub(crate) struct PairRequest {
    enabled: bool,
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
    if receiver.set_pairing(request.enabled).await {
        let message = if request.enabled {
            "Pairing mode is on. Factory-reset a device to pair it."
        } else {
            "Pairing mode is off."
        };
        (StatusCode::OK, message).into_response()
    } else {
        (StatusCode::CONFLICT, "The gateway cannot pair right now.").into_response()
    }
}
