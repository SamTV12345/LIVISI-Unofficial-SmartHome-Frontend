use axum::Json;
use axum::extract::State;
use serde::Serialize;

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
