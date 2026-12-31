//! What the history says about the heating of each room, and whether it begins early.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use livisi_history::HeatingReport;
use livisi_preheat::Kept;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::application::AppState;
use crate::heating::{Room, USUAL_DAYS, report_of, rooms};

const MOST_DAYS: i64 = 366;

#[derive(Deserialize)]
pub(crate) struct Asked {
    days: Option<i64>,
}

fn shown(room: &Room, report: &HeatingReport, preheat: &Kept) -> Value {
    json!({
        "location": room.location,
        "name": room.name,
        "minutesPerDegree": report.minutes_per_degree,
        "usualStart": report.usual_start,
        "warmUps": report.warm_ups,
        "hasWindows": !room.windows.is_empty(),
        "windowMinutes": report.window_minutes,
        "windowTimes": report.window_times,
        "preheat": preheat.rooms.contains(&room.location),
        "preheatedAt": preheat.started.get(&room.location).map(|started| started.at),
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
    let preheat = state.preheat.current().await;
    let mut reports = Vec::new();
    for room in state.home.read(rooms) {
        match report_of(&state.home, &state.history, &room, days, now).await {
            Ok(report) => reports.push(shown(&room, &report, &preheat)),
            Err(error) => {
                log::error!("{error}");
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
        }
    }
    Json(reports).into_response()
}

#[derive(Deserialize)]
pub(crate) struct Switch {
    enabled: bool,
}

pub(crate) async fn put_preheat(
    State(state): State<AppState>,
    Path(location): Path<String>,
    Json(switch): Json<Switch>,
) -> Response {
    let known = state.home.read(rooms);
    if !known.iter().any(|room| room.location == location) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match state.preheat.switch(&location, switch.enabled).await {
        Ok(()) => {
            // It may be time already.
            tokio::spawn(async move { state.preheat.check(Utc::now()).await });
            Json(json!({"enabled": switch.enabled})).into_response()
        }
        Err(error) => {
            log::error!("{error}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
