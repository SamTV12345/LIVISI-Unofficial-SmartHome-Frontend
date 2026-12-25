//! Messages to the phone: what sets them off, who gets them and how.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use livisi_notifications::application::NotificationError;
use livisi_notifications::domain::{Message, PushDevice};
use serde::Deserialize;
use serde_json::json;

use crate::application::AppState;
use crate::web::handlers::upstream_error;

/// Neither the key for SMS nor the addresses of the devices leave the gateway.
pub(crate) async fn get_notifications(State(state): State<AppState>) -> Response {
    let public_key = match state.notifications.push_public_key() {
        Ok(key) => key,
        Err(error) => return failure(NotificationError::Failed(error)),
    };
    let kept = state.notifications.current();
    let devices: Vec<_> = kept
        .devices
        .iter()
        .map(|device| json!({"id": device.id(), "name": device.name, "added_at": device.added_at}))
        .collect();
    Json(json!({
        "messages": kept.messages,
        "push": {"public_key": public_key, "devices": devices},
        "sms": {
            "has_api_key": !kept.sms.api_key.is_empty(),
            "sender": kept.sms.sender,
            "recipients": kept.sms.recipients
        }
    }))
    .into_response()
}

pub(crate) async fn put_message(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut message): Json<Message>,
) -> Response {
    message.id = id;
    done(state.notifications.put_message(message).await)
}

/// Makes the state that a scenario switches on to send a message.
pub(crate) async fn create_signal(State(state): State<AppState>) -> Response {
    match state.scenario_messages.create().await {
        Ok(Some(signal)) => (
            StatusCode::CREATED,
            Json(json!({"device": signal.device, "capability": signal.capability})),
        )
            .into_response(),
        Ok(None) => failure(NotificationError::Failed(
            "The controller did not set up the message in time.".into(),
        )),
        Err(error) => upstream_error(error),
    }
}

pub(crate) async fn delete_message(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    done(state.notifications.remove_message(&id).await)
}

#[derive(Deserialize)]
pub(crate) struct SmsUpdate {
    /// Without one the stored key stays.
    api_key: Option<String>,
    sender: String,
    recipients: Vec<String>,
}

pub(crate) async fn put_sms(
    State(state): State<AppState>,
    Json(update): Json<SmsUpdate>,
) -> Response {
    let SmsUpdate {
        api_key,
        sender,
        recipients,
    } = update;
    done(
        state
            .notifications
            .put_sms(api_key, sender, recipients)
            .await,
    )
}

#[derive(Deserialize)]
pub(crate) struct Registration {
    name: String,
    endpoint: String,
    p256dh: String,
    auth: String,
}

pub(crate) async fn register_push(
    State(state): State<AppState>,
    Json(new): Json<Registration>,
) -> Response {
    let device = PushDevice {
        name: new.name.chars().take(64).collect(),
        endpoint: new.endpoint,
        p256dh: new.p256dh,
        auth: new.auth,
        added_at: chrono::Utc::now(),
    };
    done(state.notifications.register(device).await)
}

pub(crate) async fn forget_push(
    State(state): State<AppState>,
    Path(device): Path<String>,
) -> Response {
    done(state.notifications.forget(&device).await)
}

#[derive(Deserialize)]
pub(crate) struct TestMessage {
    title: String,
    text: String,
    push: bool,
    sms: bool,
}

pub(crate) async fn send_test(
    State(state): State<AppState>,
    Json(test): Json<TestMessage>,
) -> Response {
    done(
        state
            .notifications
            .test(&test.title, &test.text, test.push, test.sms)
            .await,
    )
}

fn done(result: Result<(), NotificationError>) -> Response {
    match result {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => failure(error),
    }
}

fn failure(error: NotificationError) -> Response {
    let (status, message) = match error {
        NotificationError::Invalid(message) => (StatusCode::BAD_REQUEST, message),
        NotificationError::NotFound => (StatusCode::NOT_FOUND, "There is no such entry.".into()),
        // 502 is what the UI knows as "the controller cannot be reached".
        NotificationError::Failed(message) => (StatusCode::FAILED_DEPENDENCY, message),
    };
    (status, Json(json!({"error": message}))).into_response()
}
