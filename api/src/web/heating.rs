//! What the history says about the heating of each room.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::{Duration, Utc};
use livisi_history::{HeatingReport, Point, RoomCourses, heating_report};
use livisi_home::domain::Home;
use livisi_home::domain::home::DeviceStore;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::application::AppState;
use crate::history::series_of;

const USUAL_DAYS: i64 = 30;
const MOST_DAYS: i64 = 366;
const CLIMATE: &str = "VRCC";

#[derive(Deserialize)]
pub(crate) struct Asked {
    days: Option<i64>,
}

/// The capabilities of a room that say something about its heating.
struct Room {
    location: String,
    name: String,
    temperature: String,
    target: String,
    windows: Vec<String>,
    paused: Vec<String>,
}

fn capability_with<'a>(device: &'a DeviceStore, property: &str) -> Option<&'a str> {
    let states = device.capability_state.as_ref()?;
    states
        .0
        .iter()
        .find(|state| {
            state
                .state
                .as_ref()
                .is_some_and(|values| values.contains_key(property))
        })
        .map(|state| state.id.as_str())
}

fn rooms(home: &Home) -> Vec<Room> {
    let mut rooms: Vec<Room> = home
        .devices
        .values()
        .filter(|device| device.r#type == CLIMATE)
        .filter_map(|climate| {
            let place = climate.location_data.as_ref()?;
            let in_room = |property: &str| {
                home.devices
                    .values()
                    .filter(|device| device.location == climate.location)
                    .filter_map(|device| capability_with(device, property))
                    .map(ToOwned::to_owned)
                    .collect()
            };
            Some(Room {
                location: place.id.clone(),
                name: place.config.name.clone(),
                temperature: capability_with(climate, "temperature")?.to_owned(),
                target: capability_with(climate, "setpointTemperature")?.to_owned(),
                windows: in_room("isOpen"),
                paused: in_room("windowReductionActive"),
            })
        })
        .collect();
    rooms.sort_by(|a, b| a.name.cmp(&b.name));
    rooms
}

fn shown(room: &Room, report: &HeatingReport) -> Value {
    json!({
        "location": room.location,
        "name": room.name,
        "minutesPerDegree": report.minutes_per_degree,
        "usualStart": report.usual_start,
        "warmUps": report.warm_ups,
        "hasWindows": !room.windows.is_empty(),
        "windowMinutes": report.window_minutes,
        "windowTimes": report.window_times,
    })
}

pub(crate) async fn get_heating_report(
    State(state): State<AppState>,
    Query(asked): Query<Asked>,
) -> Response {
    let days = asked.days.unwrap_or(USUAL_DAYS);
    if !(1..=MOST_DAYS).contains(&days) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let now = Utc::now();
    let start = now - Duration::days(days);
    let course = async |capability: &str, property: &str| -> Result<Vec<Point>, String> {
        match series_of(&state.home, capability, property) {
            Some(series) => state.history.every_reading(&series, start, now).await,
            None => Ok(Vec::new()),
        }
    };
    let reports = async {
        let mut reports = Vec::new();
        for room in state.home.read(rooms) {
            let mut courses = RoomCourses {
                temperature: course(&room.temperature, "temperature").await?,
                target: course(&room.target, "setpointTemperature").await?,
                ..RoomCourses::default()
            };
            for window in &room.windows {
                courses.windows.push(course(window, "isOpen").await?);
            }
            for paused in &room.paused {
                courses
                    .paused
                    .push(course(paused, "windowReductionActive").await?);
            }
            reports.push(shown(&room, &heating_report(&courses, now)));
        }
        Ok::<_, String>(reports)
    };
    match reports.await {
        Ok(reports) => Json(reports).into_response(),
        Err(error) => {
            log::error!("{error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
