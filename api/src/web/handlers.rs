use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::{Value, json};
use utoipa::OpenApi;

use livisi_exposure::application::ExposureError;
use livisi_exposure::domain::{Ability, DeviceId, Protocol};
use livisi_home::application::{ControllerError, FailureKind, SunTimesError};
use livisi_home::domain::action::ActionPost;
use livisi_home::domain::email::EmailAPI;
use livisi_home::domain::home_setup::HomeSetupResponse;
use livisi_home::domain::interaction::{FieldValue, ValueItem};
use livisi_home::domain::livisi_response_type::{ErrorConstruct, LivisResponseType};
use livisi_home::domain::location::LocationResponse;
use livisi_home::domain::message::MessageRead;
use livisi_sentry::domain::SentrySettings;
use std::collections::HashMap;

use crate::application::AppState;
use crate::web::openapi_doc;
use crate::web::sorting::{
    sorted_data_value, sorted_devices_map_value, sorted_interactions, sorted_locations,
};

/// Maps a failed request to the controller: 502 when that is a real one, which did not answer or
/// refused. In standalone mode nobody else is asked, so there it is 501 for what the gateway cannot
/// do and 500 for what went wrong; a 502 would send people to look for a controller there is none of.
pub(super) fn upstream_error(err: ControllerError) -> Response {
    let status = match err.kind() {
        FailureKind::Upstream => StatusCode::BAD_GATEWAY,
        FailureKind::Local => StatusCode::INTERNAL_SERVER_ERROR,
        FailureKind::Unsupported => StatusCode::NOT_IMPLEMENTED,
    };
    log::error!("The controller did not do it ({status}): {err}");
    (status, Json(reason(&err))).into_response()
}

/// Why it did not work: a text for everybody, and what the controller answered as it answered it.
fn reason(error: &ControllerError) -> Value {
    match error.refusal() {
        Some(refusal) => refusal_body(refusal),
        None => json!({ "error": error.to_string() }),
    }
}

fn refusal_body(refusal: &ErrorConstruct) -> Value {
    json!({
        "error": refusal.to_string(),
        "errorcode": refusal.errorcode,
        "description": refusal.description,
        "messages": refusal.messages,
    })
}

/// Answers with the upstream result as JSON, or a 502 when the SHC could not be reached.
fn upstream<T: Serialize>(result: Result<T, ControllerError>) -> Response {
    match result {
        Ok(value) => Json(value).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_status(State(state): State<AppState>) -> Response {
    match state.home.status().await {
        Ok(status) => Json(status).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_users(State(state): State<AppState>) -> Response {
    upstream(state.home.users().await)
}

pub(crate) async fn get_devices(State(state): State<AppState>) -> Response {
    let devices = state
        .home
        .read(|data| sorted_devices_map_value(&data.devices));
    Json(devices).into_response()
}

pub(crate) async fn get_device_states(State(state): State<AppState>) -> Response {
    upstream(state.home.device_states().await)
}

pub(crate) async fn get_hash(State(state): State<AppState>) -> Response {
    upstream(state.home.hash().await)
}

pub(crate) async fn get_openapi_json() -> impl IntoResponse {
    Json(openapi_doc::ApiDoc::openapi())
}

pub(crate) async fn install_product(
    State(state): State<AppState>,
    Path(product_type): Path<String>,
) -> Response {
    upstream(state.home.install_product(product_type).await)
}

pub(crate) async fn get_products(State(state): State<AppState>) -> Response {
    upstream(state.home.products().await)
}

pub(crate) async fn get_messages(State(state): State<AppState>) -> Response {
    match state.home.messages().await {
        Ok(messages) => Json(messages).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
) -> Response {
    upstream(state.home.message(message_id).await)
}

pub(crate) async fn delete_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
) -> Response {
    match state.home.delete_message(message_id).await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn update_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
    Json(message_read): Json<MessageRead>,
) -> Response {
    match state
        .home
        .mark_message_read(message_id, message_read.read)
        .await
    {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_locations(State(state): State<AppState>) -> Response {
    let locations = state
        .home
        .read(|data| sorted_locations(&data.locations, &data.devices));
    Json(locations).into_response()
}

pub(crate) async fn get_location_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    upstream(state.home.location(id).await)
}

/// Standalone owns its rooms, so after one changes the home must be refreshed for `/api/all` to
/// show it — in proxy mode the SHC's websocket does that. No-op outside standalone.
async fn refresh_rooms_in_standalone(state: &AppState) {
    if state.mode == crate::application::Mode::Standalone {
        state.home.refresh_locations().await;
    }
}

pub(crate) async fn create_location(
    State(state): State<AppState>,
    Json(location_data): Json<LocationResponse>,
) -> Response {
    let result = state.home.create_location(location_data).await;
    if result.is_ok() {
        refresh_rooms_in_standalone(&state).await;
    }
    upstream(result)
}

pub(crate) async fn update_location(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(location_data): Json<LocationResponse>,
) -> Response {
    let result = state.home.update_location(id, location_data).await;
    if result.is_ok() {
        refresh_rooms_in_standalone(&state).await;
    }
    upstream(result)
}

pub(crate) async fn delete_location(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let result = state.home.delete_location(id).await;
    if result.is_ok() {
        refresh_rooms_in_standalone(&state).await;
    }
    upstream(result)
}

pub(crate) async fn get_capabilities(State(state): State<AppState>) -> Response {
    let capabilities = state.home.read(|data| data.capabilities.clone());
    Json(capabilities).into_response()
}

pub(crate) async fn get_capability_states(State(state): State<AppState>) -> Response {
    match state.home.capability_states().await {
        Ok(states) => Json(states).into_response(),
        Err(err) => upstream_error(err),
    }
}

/// One capability as the controller stores it; the list leaves out settings the gateway does not know.
pub(crate) async fn get_capability_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.home.capability(id).await {
        Ok(capability) => Json(capability).into_response(),
        Err(err) => upstream_error(err),
    }
}

/// Changes the given settings of a capability, e.g. the valve type of a heating circuit.
pub(crate) async fn update_capability_config(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(changes): Json<serde_json::Map<String, Value>>,
) -> Response {
    match state.home.configure_capability(id, changes).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_user_storage(State(state): State<AppState>) -> Response {
    let user_storage = state.home.read(|data| data.user_storage.clone());
    Json(user_storage).into_response()
}

pub(crate) async fn get_home_setup(State(state): State<AppState>) -> impl IntoResponse {
    match state.home.home_setup().await {
        Ok(home_setup) => (StatusCode::OK, Json(home_setup)).into_response(),
        Err(error) => upstream_error(error),
    }
}

pub(crate) async fn update_home_setup(
    State(state): State<AppState>,
    Json(setup): Json<HomeSetupResponse>,
) -> Response {
    match state.home.update_home_setup(setup).await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_sun_times(State(state): State<AppState>) -> Response {
    match state.home.sun_times().await {
        Ok(times) => (StatusCode::OK, Json(times)).into_response(),
        Err(SunTimesError::Controller(error)) => upstream_error(error),
        Err(SunTimesError::UnreadableLocation(geo_location)) => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "Invalid geoLocation in home setup",
                "geoLocation": geo_location
            })),
        )
            .into_response(),
    }
}

pub(crate) async fn post_action(
    State(state): State<AppState>,
    Json(action_data): Json<ActionPost>,
) -> Response {
    match state.home.post_action(action_data).await {
        Ok(LivisResponseType::Ok(result)) => (StatusCode::OK, Json(result)).into_response(),
        Ok(LivisResponseType::Err(err)) => map_livisi_error(err),
        Err(err) => upstream_error(err),
    }
}

/// Where to raise the logging: the whole controller for a while, or one add-in
/// at an explicit level (the CoSip add-in logs the device key exchange there).
#[derive(serde::Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum LoggingTarget {
    /// The controller itself; time-limited via `expiresAfterMinutes`.
    #[default]
    Core,
    /// The CoSip add-in (`/product/CosipDevices.RWE/1.0`); set by `level`.
    Cosip,
}

/// Parameters for `SetLoggingConfig`. Which fields apply depends on `target`:
/// core uses `expiresAfterMinutes` (+ optional `module`), cosip uses `level`.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShcLoggingRequest {
    #[serde(default)]
    target: LoggingTarget,
    /// core: minutes after which the controller returns to its normal level.
    #[serde(default)]
    expires_after_minutes: Option<u32>,
    /// core: optional module/add-in to raise; empty means all.
    #[serde(default)]
    module: Option<String>,
    /// cosip: Serilog level 0=Verbose, 1=Debug, 2=Information, 3=Warning,
    /// 4=Error, 5=Fatal. 0 or 1 is needed to log the device key exchange.
    #[serde(default)]
    level: Option<i32>,
    /// cosip: which `LoggingGroups` member to raise (DeviceCommunication,
    /// BackendCommunication, Configuration, StartupInitializationUpdate).
    /// Empty/absent defaults to DeviceCommunication (the key exchange).
    #[serde(default)]
    logging_group: Option<String>,
}

/// The CoSip add-in that handles Sipcos/CoSip devices and their key exchange.
const COSIP_ADDIN_TARGET: &str = "/product/CosipDevices.RWE/1.0";
const COSIP_ADDIN_NAMESPACE: &str = "CosipDevices.RWE";

fn logging_constant(value: FieldValue) -> ValueItem {
    ValueItem {
        r#type: "Constant".to_owned(),
        value: Some(value),
    }
}

/// Raises the SHC's logging level by sending the `SetLoggingConfig` action.
/// `target: "core"` raises the controller for `expiresAfterMinutes`; `"cosip"`
/// sets the CoSip add-in to `level` (0/1 to capture the device key exchange).
pub(crate) async fn set_shc_logging(
    State(state): State<AppState>,
    Json(body): Json<ShcLoggingRequest>,
) -> Response {
    let action = if body.target == LoggingTarget::Cosip {
        let mut params = HashMap::new();
        params.insert(
            "loggingLevel".to_owned(),
            logging_constant(FieldValue::IntegerValue(body.level.unwrap_or(0))),
        );
        // The CoSip add-in's `SetLoggingConfig` declares `loggingGroup` as a
        // mandatory `Constant` string (a missing key gives errorcode 1005
        // "mandatory", a null value gives "expected a basic type"). The add-in
        // parses the string against its `LoggingGroups` enum, so only its four
        // members are meaningful: DeviceCommunication, BackendCommunication,
        // Configuration, StartupInitializationUpdate (there is no "all" — the
        // controller omits the key internally for that, which the HTTP API does
        // not allow). The device key exchange and inclusion are logged under
        // DeviceCommunication, so default to it; the caller may override.
        let group = body
            .logging_group
            .as_deref()
            .filter(|group| !group.is_empty())
            .unwrap_or("DeviceCommunication");
        params.insert(
            "loggingGroup".to_owned(),
            logging_constant(FieldValue::StringValue(group.to_owned())),
        );
        ActionPost {
            r#type: "SetLoggingConfig".to_owned(),
            id: crate::restore::action_id(),
            namespace: COSIP_ADDIN_NAMESPACE.to_owned(),
            target: COSIP_ADDIN_TARGET.to_owned(),
            params: Some(params),
        }
    } else {
        let controller = state.home.read(|home| {
            home.devices
                .iter()
                .find(|(_, device)| matches!(device.r#type.as_str(), "SHC" | "SHCA"))
                .map(|(id, _)| id.clone())
        });
        let Some(controller) = controller else {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "The controller is not known yet." })),
            )
                .into_response();
        };
        let mut params = HashMap::new();
        params.insert(
            "reason".to_owned(),
            logging_constant(FieldValue::StringValue("gateway".to_owned())),
        );
        params.insert(
            "expiresAfterMinutes".to_owned(),
            logging_constant(FieldValue::IntegerValue(
                body.expires_after_minutes.unwrap_or(60) as i32,
            )),
        );
        if let Some(module) = body.module.filter(|module| !module.is_empty()) {
            params.insert(
                "module".to_owned(),
                logging_constant(FieldValue::StringValue(module)),
            );
        }
        ActionPost {
            r#type: "SetLoggingConfig".to_owned(),
            id: crate::restore::action_id(),
            namespace: crate::restore::CONTROLLER_NAMESPACE.to_owned(),
            target: format!("/device/{controller}"),
            params: Some(params),
        }
    };
    match state.home.post_action(action).await {
        Ok(LivisResponseType::Ok(result)) => (StatusCode::OK, Json(result)).into_response(),
        Ok(LivisResponseType::Err(err)) => map_livisi_error(err),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_relationship(State(state): State<AppState>) -> Response {
    upstream(state.home.relationships().await)
}

pub(crate) async fn get_local_tokens(State(state): State<AppState>) -> Response {
    upstream(state.home.local_tokens().await)
}

pub(crate) async fn get_interactions(State(state): State<AppState>) -> Response {
    match state.home.interactions().await {
        Ok(interactions) => Json(sorted_interactions(&interactions)).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_interaction_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    upstream(state.home.interaction(id).await)
}

pub(crate) async fn update_interaction_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    match state.home.update_interaction(id, body).await {
        Ok(response) => {
            // The scenario may have been the last one to use a message.
            let messages = state.scenario_messages.clone();
            tokio::spawn(async move { messages.tidy_up().await });
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn create_interaction(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Response {
    match state.home.create_interaction(body).await {
        Ok(response) => (StatusCode::OK, Json(response)).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn delete_interaction_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.home.delete_interaction(id).await {
        Ok(response) => {
            // The scenario may have been the last one to use a message.
            let messages = state.scenario_messages.clone();
            tokio::spawn(async move { messages.tidy_up().await });
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => upstream_error(err),
    }
}

/// Standalone has no SHC websocket, so after a device is added or renamed the web layer stands in
/// for it: it refreshes the home so the device shows with its new name, and tells the UI the
/// configuration changed so the add-device flow can finish. In proxy mode the SHC does this itself.
async fn announce_config_change(state: &AppState, id: &str) {
    if state.mode != crate::application::Mode::Standalone {
        return;
    }
    state.home.refresh_devices_and_locations().await;
    let event: Result<livisi_home::domain::socket_event::SocketEvent, _> =
        serde_json::from_value(json!({
            "type": "ConfigurationChanged",
            "source": "/device/standalone-controller",
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "data": { "devices": [ { "id": id } ] },
        }));
    match event {
        Ok(event) => state.live.send(&event),
        // The shape is fixed, so this cannot happen; never fail the request over it.
        Err(err) => log::error!("Could not build the ConfigurationChanged event: {err}"),
    }
}

pub(crate) async fn update_device_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    let device_id = id.clone();
    match state.home.update_device(id, body).await {
        Ok(response) => {
            announce_config_change(&state, &device_id).await;
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn create_device(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Response {
    let device_id = body.get("id").and_then(Value::as_str).map(str::to_string);
    match state.home.create_device(body).await {
        Ok(response) => {
            if let Some(id) = &device_id {
                announce_config_change(&state, id).await;
            }
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn delete_device_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.home.delete_device(id.clone()).await {
        Ok(response) => {
            announce_config_change(&state, &id).await;
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn trigger_interaction(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.home.trigger_interaction(id).await {
        Ok(response) => (StatusCode::OK, Json(response)).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_all_api(State(state): State<AppState>) -> Response {
    let mut all = state.home.read(sorted_data_value);
    state.scenario_messages.hide(&mut all);
    Json(all).into_response()
}

pub(crate) async fn unmount_usb_storage(State(state): State<AppState>) -> Response {
    match state.home.unmount_usb_storage().await {
        Ok(()) => (StatusCode::OK, "USB storage unmounted.").into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_usb_status(State(state): State<AppState>) -> Response {
    match state.home.usb_status().await {
        Ok(status) => Json(status).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_email_settings(State(state): State<AppState>) -> Response {
    match state.home.email_settings().await {
        Ok(email) => Json(email).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn update_email_settings(
    State(state): State<AppState>,
    Json(email_data): Json<EmailAPI>,
) -> Response {
    match state.home.update_email_settings(email_data).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn test_email(State(state): State<AppState>) -> Response {
    upstream(state.home.test_email().await)
}

pub(crate) async fn get_sentry_settings(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.sentry.settings())
}

pub(crate) async fn update_sentry_settings(
    State(state): State<AppState>,
    Json(sentry_settings): Json<SentrySettings>,
) -> Response {
    match state.sentry.update_settings(sentry_settings).await {
        Ok(updated_settings) => (StatusCode::OK, Json(updated_settings)).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": err
            })),
        )
            .into_response(),
    }
}

pub(crate) async fn test_sentry_notification(State(state): State<AppState>) -> Response {
    match state.sentry.test_notification().await {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({
                "result": "sent"
            })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": err
            })),
        )
            .into_response(),
    }
}

pub(crate) async fn get_capabilities_temperature(
    State(state): State<AppState>,
    uri: Uri,
) -> Response {
    if uri.path() != "/data/capability" {
        return (StatusCode::BAD_REQUEST, "Invalid URL").into_response();
    }

    let full_url = uri
        .path_and_query()
        .map(|path_and_query| path_and_query.as_str().to_string())
        .unwrap_or_else(|| uri.path().to_string());

    match state.home.historic_data(&full_url).await {
        Ok(response) => Json(response).into_response(),
        Err(err) => upstream_error(err),
    }
}

fn map_livisi_error(err: ErrorConstruct) -> Response {
    let status =
        StatusCode::from_u16(err.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, Json(refusal_body(&err))).into_response()
}

/// The protocols a device can be offered to. A new adapter adds its name here.
const EXPOSURE_PROTOCOLS: [&str; 3] = ["matter", "homekit", "mqtt"];

/// Whether `protocol` can carry `device` at all - what it cannot carry is not offered to select.
fn protocol_supports(protocol: &str, device: &livisi_exposure::domain::ExposedDevice) -> bool {
    match protocol {
        "matter" => livisi_matter::supports(device),
        "homekit" => livisi_homekit::supports(device),
        "mqtt" => livisi_mqtt::supports(device),
        _ => false,
    }
}

fn exposure_protocol(name: &str) -> Option<Protocol> {
    if EXPOSURE_PROTOCOLS.contains(&name) {
        Protocol::new(name).ok()
    } else {
        None
    }
}

fn unknown_protocol(name: &str) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": format!("unknown protocol {name}") })),
    )
        .into_response()
}

fn exposure_error(error: ExposureError) -> Response {
    let (status, message) = match error {
        ExposureError::UnknownDevice => (StatusCode::NOT_FOUND, "no such device".to_string()),
        ExposureError::NotExposed => (StatusCode::FORBIDDEN, "device is not selected".to_string()),
        ExposureError::Unsupported => (
            StatusCode::BAD_REQUEST,
            "the device cannot do that".to_string(),
        ),
        ExposureError::Home(error) => (StatusCode::BAD_GATEWAY, error.0),
        ExposureError::Store(error) => (StatusCode::INTERNAL_SERVER_ERROR, error.0),
    };
    (status, Json(json!({ "error": message }))).into_response()
}

fn ability_name(ability: &Ability) -> &'static str {
    match ability {
        Ability::Switch { .. } => "switch",
        Ability::Thermostat { .. } => "thermostat",
        Ability::Contact { .. } => "contact",
        Ability::Light { .. } => "light",
        Ability::Smoke { .. } => "smoke",
        Ability::Motion { .. } => "motion",
        Ability::Humidity { .. } => "humidity",
    }
}

/// What a person needs to pair the gateway: a QR code to scan and the code to type in.
fn pairing_json(manual_code: &str, qr_text: &str, qr_size: u32, qr_modules: &[bool]) -> Value {
    // One character per module, row by row: small, and the page needs no QR library.
    let modules: String = qr_modules
        .iter()
        .map(|dark| if *dark { '1' } else { '0' })
        .collect();
    json!({
        "manualCode": manual_code,
        "qrText": qr_text,
        "qrSize": qr_size,
        "qrModules": modules,
    })
}

/// What a person needs to pair the gateway with Matter, once there is something.
async fn matter_pairing(state: &AppState) -> Option<Value> {
    match livisi_matter::pairing_info(state.protocol_store.as_ref()).await {
        Ok(info) => info.map(|info| {
            pairing_json(
                &info.manual_code,
                &info.qr_text,
                info.qr_size,
                &info.qr_modules,
            )
        }),
        Err(error) => {
            log::warn!("Could not read the Matter pairing: {error}");
            None
        }
    }
}

/// What a person needs to pair the gateway with HomeKit, once there is something.
async fn homekit_pairing(state: &AppState) -> Option<Value> {
    match livisi_homekit::pairing_info(state.protocol_store.as_ref()).await {
        Ok(info) => info.map(|info| {
            pairing_json(
                &info.manual_code,
                &info.qr_text,
                info.qr_size,
                &info.qr_modules,
            )
        }),
        Err(error) => {
            log::warn!("Could not read the HomeKit pairing: {error}");
            None
        }
    }
}

/// Opens a fresh Matter commissioning window on the gateway's existing pairing code, so a
/// second ecosystem (e.g. Apple Home) can pair even when the one that commissioned the bridge
/// first (e.g. Alexa) does not offer to share it.
pub(crate) async fn post_reopen_matter_pairing_window(State(state): State<AppState>) -> Response {
    let matter = exposure_protocol("matter").expect("matter is a protocol");
    if !state.exposure.is_enabled(&matter) {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Matter ist nicht aktiv." })),
        )
            .into_response();
    }
    match state.matter_control.reopen_pairing_window().await {
        Ok(()) => (StatusCode::OK, Json(json!({ "result": "opened" }))).into_response(),
        Err(error) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": error }))).into_response(),
    }
}

/// Every device that can be offered to the protocol, and whether it is.
pub(crate) async fn get_exposure(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Response {
    let Some(protocol) = exposure_protocol(&name) else {
        return unknown_protocol(&name);
    };
    let (mut candidates, selected) = match tokio::try_join!(
        state.exposure.candidates(),
        state.exposure.selection(&protocol)
    ) {
        Ok(both) => both,
        Err(error) => return exposure_error(error),
    };
    // Only what this protocol can carry is offered; a device it cannot carry would be selected
    // for nothing.
    candidates.retain(|device| protocol_supports(&name, device));
    let devices: Vec<Value> = candidates
        .iter()
        .map(|device| {
            json!({
                "id": device.id.0,
                "name": device.name,
                "room": device.room,
                "abilities": device.abilities.iter().map(ability_name).collect::<Vec<_>>(),
                "reachable": device.reachable,
                "selected": selected.contains(&device.id),
            })
        })
        .collect();
    let active = state.exposure.is_enabled(&protocol);
    let pairing = if active {
        match name.as_str() {
            "matter" => matter_pairing(&state).await,
            "homekit" => homekit_pairing(&state).await,
            _ => None,
        }
    } else {
        None
    };
    Json(json!({
        "devices": devices,
        "active": active,
        "pairing": pairing,
    }))
    .into_response()
}

#[derive(serde::Deserialize)]
pub(crate) struct ExposureSwitch {
    enabled: bool,
}

/// Switches a protocol on or off. Its bridge follows within a few seconds.
pub(crate) async fn put_exposure_switch(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<ExposureSwitch>,
) -> Response {
    let Some(protocol) = exposure_protocol(&name) else {
        return unknown_protocol(&name);
    };
    match state.exposure.set_enabled(&protocol, body.enabled).await {
        Ok(()) => {
            log::info!(
                "{name} was switched {}.",
                if body.enabled { "on" } else { "off" }
            );
            Json(json!({ "enabled": body.enabled })).into_response()
        }
        Err(error) => exposure_error(error),
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct ExposureSelection {
    selected: bool,
}

/// Offers a device to the protocol, or takes it back.
pub(crate) async fn put_exposure(
    State(state): State<AppState>,
    Path((name, device)): Path<(String, String)>,
    Json(body): Json<ExposureSelection>,
) -> Response {
    let Some(protocol) = exposure_protocol(&name) else {
        return unknown_protocol(&name);
    };
    let device = DeviceId(device);
    if body.selected {
        let known = match state.exposure.candidates().await {
            Ok(candidates) => candidates,
            Err(error) => return exposure_error(error),
        };
        if !known
            .iter()
            .any(|candidate| candidate.id == device && protocol_supports(&name, candidate))
        {
            return exposure_error(ExposureError::UnknownDevice);
        }
    }
    match state
        .exposure
        .select(&protocol, &device, body.selected)
        .await
    {
        Ok(()) => Json(json!({ "id": device.0, "selected": body.selected })).into_response(),
        Err(error) => exposure_error(error),
    }
}
