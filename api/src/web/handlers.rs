use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sunrise::{Coordinates, SolarDay, SolarEvent};
use utoipa::OpenApi;

use livisi_alerting::SentrySettings;
use livisi_shc::api_lib::ApiError;
use livisi_shc::api_lib::action::ActionPost;
use livisi_shc::api_lib::email::EmailAPI;
use livisi_shc::api_lib::livisi_response_type::{ErrorConstruct, LivisResponseType};
use livisi_shc::api_lib::location::LocationResponse;
use livisi_shc::api_lib::message::MessageRead;

use crate::application::AppState;
use crate::web::openapi_doc;
use crate::web::sorting::{
    sorted_data_value, sorted_devices_map_value, sorted_interactions, sorted_locations,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SunTimesResponse {
    geo_location: String,
    latitude: f64,
    longitude: f64,
    sunrise: Option<String>,
    sunset: Option<String>,
    next_sunrise: Option<String>,
    next_sunset: Option<String>,
    next_event_name: Option<String>,
    next_event_at: Option<String>,
}

/// Maps a failed upstream Livisi request to a 502 Bad Gateway instead of
/// panicking the request handler.
fn upstream_error(err: ApiError) -> Response {
    log::error!("Upstream Livisi request failed: {}", err);
    (
        StatusCode::BAD_GATEWAY,
        Json(json!({ "error": err.to_string() })),
    )
        .into_response()
}

/// Answers with the upstream result as JSON, or a 502 when the SHC could not be reached.
fn upstream<T: Serialize>(result: Result<T, ApiError>) -> Response {
    match result {
        Ok(value) => Json(value).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_status(State(state): State<AppState>) -> Response {
    match state.shc.status.get_status().await {
        Ok(status) => Json(status).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_users(State(state): State<AppState>) -> Response {
    upstream(state.shc.users.get_users().await)
}

pub(crate) async fn get_devices(State(state): State<AppState>) -> Response {
    let devices = state
        .registry
        .read(|data| sorted_devices_map_value(&data.devices));
    Json(devices).into_response()
}

pub(crate) async fn get_device_states(State(state): State<AppState>) -> Response {
    upstream(state.shc.devices.get_all_device_states().await)
}

pub(crate) async fn get_hash(State(state): State<AppState>) -> Response {
    upstream(state.shc.hash.get_hash().await)
}

pub(crate) async fn get_openapi_json() -> impl IntoResponse {
    Json(openapi_doc::ApiDoc::openapi())
}

pub(crate) async fn get_products(State(state): State<AppState>) -> Response {
    upstream(state.shc.product.get_products().await)
}

pub(crate) async fn get_messages(State(state): State<AppState>) -> Response {
    match state.shc.messages.get_messages().await {
        Ok(messages) => Json(messages).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
) -> Response {
    upstream(state.shc.messages.get_message_by_id(message_id).await)
}

pub(crate) async fn delete_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
) -> Response {
    let response = match state.shc.messages.delete_message_by_id(message_id).await {
        Ok(response) => response,
        Err(err) => return upstream_error(err),
    };
    if response.status().is_success() {
        StatusCode::OK.into_response()
    } else {
        StatusCode::BAD_REQUEST.into_response()
    }
}

pub(crate) async fn update_message_by_id(
    State(state): State<AppState>,
    Path(message_id): Path<String>,
    Json(message_read): Json<MessageRead>,
) -> Response {
    let response = state
        .shc
        .messages
        .update_mesage_read(
            message_id,
            MessageRead {
                read: message_read.read,
            },
        )
        .await;
    let response = match response {
        Ok(response) => response,
        Err(err) => return upstream_error(err),
    };
    if response.status().is_success() {
        StatusCode::OK.into_response()
    } else {
        StatusCode::BAD_REQUEST.into_response()
    }
}

pub(crate) async fn get_locations(State(state): State<AppState>) -> Response {
    let locations = state
        .registry
        .read(|data| sorted_locations(&data.locations, &data.devices));
    Json(locations).into_response()
}

pub(crate) async fn get_location_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    upstream(state.shc.locations.get_location_by_id(id).await)
}

pub(crate) async fn create_location(
    State(state): State<AppState>,
    Json(location_data): Json<LocationResponse>,
) -> Response {
    upstream(state.shc.locations.create_location(location_data).await)
}

pub(crate) async fn update_location(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(location_data): Json<LocationResponse>,
) -> Response {
    upstream(state.shc.locations.update_location(location_data, id).await)
}

pub(crate) async fn delete_location(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    upstream(state.shc.locations.delete_location(id).await)
}

pub(crate) async fn get_capabilities(State(state): State<AppState>) -> Response {
    let capabilities = state.registry.read(|data| data.capabilities.clone());
    Json(capabilities).into_response()
}

pub(crate) async fn get_capability_states(State(state): State<AppState>) -> Response {
    match state.shc.capabilities.get_all_capability_states().await {
        Ok(states) => Json(states).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_user_storage(State(state): State<AppState>) -> Response {
    let user_storage = state.registry.read(|data| data.user_storage.clone());
    Json(user_storage).into_response()
}

pub(crate) async fn get_home_setup(State(state): State<AppState>) -> impl IntoResponse {
    match state.shc.home.get_home_setup().await {
        Ok(home_setup) => (StatusCode::OK, Json(home_setup)).into_response(),
        Err(error) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "error": error
            })),
        )
            .into_response(),
    }
}

pub(crate) async fn get_sun_times(State(state): State<AppState>) -> Response {
    let home_setup = match state.shc.home.get_home_setup().await {
        Ok(home_setup) => home_setup,
        Err(error) => {
            return (
                StatusCode::BAD_GATEWAY,
                Json(json!({
                    "error": error
                })),
            )
                .into_response();
        }
    };
    let geo_location = home_setup.config.geo_location.clone();
    let (latitude, longitude) = match parse_geo_location(&geo_location) {
        Some(coords) => coords,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "Invalid geoLocation in home setup",
                    "geoLocation": geo_location
                })),
            )
                .into_response();
        }
    };

    let now = Utc::now();
    let today = now.date_naive();
    let tomorrow = today.checked_add_days(Days::new(1)).unwrap_or(today);

    let sunrise_today = solar_event_time_for_date(latitude, longitude, today, SolarEvent::Sunrise);
    let sunset_today = solar_event_time_for_date(latitude, longitude, today, SolarEvent::Sunset);
    let sunrise_tomorrow =
        solar_event_time_for_date(latitude, longitude, tomorrow, SolarEvent::Sunrise);
    let sunset_tomorrow =
        solar_event_time_for_date(latitude, longitude, tomorrow, SolarEvent::Sunset);

    let next_sunrise = first_future_event(now, sunrise_today, sunrise_tomorrow);
    let next_sunset = first_future_event(now, sunset_today, sunset_tomorrow);

    let next_event = match (next_sunrise, next_sunset) {
        (Some(sunrise), Some(sunset)) => {
            if sunrise <= sunset {
                Some(("sunrise".to_string(), sunrise))
            } else {
                Some(("sunset".to_string(), sunset))
            }
        }
        (Some(sunrise), None) => Some(("sunrise".to_string(), sunrise)),
        (None, Some(sunset)) => Some(("sunset".to_string(), sunset)),
        (None, None) => None,
    };

    let response = SunTimesResponse {
        geo_location,
        latitude,
        longitude,
        sunrise: sunrise_today.map(|time| time.to_rfc3339()),
        sunset: sunset_today.map(|time| time.to_rfc3339()),
        next_sunrise: next_sunrise.map(|time| time.to_rfc3339()),
        next_sunset: next_sunset.map(|time| time.to_rfc3339()),
        next_event_name: next_event.as_ref().map(|event| event.0.clone()),
        next_event_at: next_event.map(|event| event.1.to_rfc3339()),
    };

    (StatusCode::OK, Json(response)).into_response()
}

pub(crate) async fn post_action(
    State(state): State<AppState>,
    Json(action_data): Json<ActionPost>,
) -> Response {
    match state.shc.action.post_action(action_data).await {
        Ok(LivisResponseType::Ok(result)) => (StatusCode::OK, Json(result)).into_response(),
        Ok(LivisResponseType::Err(err)) => map_livisi_error(err),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_relationship(State(state): State<AppState>) -> Response {
    upstream(state.shc.relationship.get_relationship().await)
}

pub(crate) async fn get_interactions(State(state): State<AppState>) -> Response {
    match state.shc.interaction.get_interaction().await {
        Ok(interactions) => Json(sorted_interactions(&interactions)).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_interaction_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    upstream(state.shc.interaction.get_interaction_by_id(id).await)
}

pub(crate) async fn update_interaction_by_id(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Response {
    match state
        .shc
        .interaction
        .update_interaction_by_id(id, body)
        .await
    {
        Ok(response) => {
            match state.shc.interaction.get_interaction().await {
                Ok(refreshed_interactions) => state
                    .registry
                    .write(|data| data.set_interactions(refreshed_interactions)),
                Err(err) => log::error!(
                    "Updated interaction but could not refresh the cached list: {}",
                    err
                ),
            }
            (StatusCode::OK, Json(response)).into_response()
        }
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

pub(crate) async fn trigger_interaction(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.shc.interaction.trigger_interaction(id).await {
        Ok(response) => (StatusCode::OK, Json(response)).into_response(),
        Err(err) => (StatusCode::BAD_GATEWAY, Json(json!({ "error": err }))).into_response(),
    }
}

pub(crate) async fn get_all_api(State(state): State<AppState>) -> Response {
    let all = state.registry.read(sorted_data_value);
    Json(all).into_response()
}

pub(crate) async fn unmount_usb_storage(State(state): State<AppState>) -> Response {
    match state.shc.usb_service.unmount_usb_storage().await {
        Ok(()) => (StatusCode::OK, "USB storage unmounted.").into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_usb_status(State(state): State<AppState>) -> Response {
    match state.shc.usb_service.get_usb_status().await {
        Ok(status) => Json(status).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_email_settings(State(state): State<AppState>) -> Response {
    match state.shc.email.get_email_settings().await {
        Ok(email) => Json(email).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn update_email_settings(
    State(state): State<AppState>,
    Json(email_data): Json<EmailAPI>,
) -> Response {
    let status = match state.shc.email.update_email_settings(&email_data).await {
        Ok(status) => status,
        Err(err) => return upstream_error(err),
    };
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    // Only what the SHC accepted may end up in the cache.
    if status.is_success() {
        state.registry.write(|data| data.set_email(email_data));
    }
    status.into_response()
}

pub(crate) async fn test_email(State(state): State<AppState>) -> Response {
    upstream(state.shc.email.test_email().await)
}

pub(crate) async fn get_sentry_settings(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.alerting.get_settings())
}

pub(crate) async fn update_sentry_settings(
    State(state): State<AppState>,
    Json(sentry_settings): Json<SentrySettings>,
) -> Response {
    match state.alerting.update_settings(sentry_settings).await {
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
    match state.alerting.test_notification().await {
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

    match state.shc.capabilities.get_historic_data(&full_url).await {
        Ok(response) => Json(response).into_response(),
        Err(err) => upstream_error(err),
    }
}

fn parse_geo_location(geo_location: &str) -> Option<(f64, f64)> {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();

    for char in geo_location.chars() {
        if char.is_ascii_digit() || char == '.' || char == '-' || char == '+' {
            current.push(char);
        } else if !current.is_empty() {
            tokens.push(current.clone());
            current.clear();
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    if tokens.len() < 2 {
        return None;
    }

    let mut first = tokens[0].parse::<f64>().ok()?;
    let mut second = tokens[1].parse::<f64>().ok()?;

    if !(-90.0..=90.0).contains(&first)
        && (-90.0..=90.0).contains(&second)
        && (-180.0..=180.0).contains(&first)
    {
        std::mem::swap(&mut first, &mut second);
    }

    if !(-90.0..=90.0).contains(&first) || !(-180.0..=180.0).contains(&second) {
        return None;
    }

    Some((first, second))
}

fn solar_event_time_for_date(
    latitude: f64,
    longitude: f64,
    date: NaiveDate,
    event: SolarEvent,
) -> Option<DateTime<Utc>> {
    let coordinates = Coordinates::new(latitude, longitude)?;
    SolarDay::new(coordinates, date).event_time(event)
}

fn first_future_event(
    now: DateTime<Utc>,
    first: Option<DateTime<Utc>>,
    second: Option<DateTime<Utc>>,
) -> Option<DateTime<Utc>> {
    if let Some(time) = first
        && time > now
    {
        return Some(time);
    }
    second.filter(|time| *time > now)
}

fn map_livisi_error(err: ErrorConstruct) -> Response {
    let status = err.status_code();
    (status, Json(err)).into_response()
}
