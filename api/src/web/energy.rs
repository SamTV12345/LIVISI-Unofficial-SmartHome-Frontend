//! What the energy meters and batteries recorded: on the controller, and what the gateway kept of it.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::DateTime;
use livisi_home::domain::energy::{EnergyFlow, EnergyKind, EnergyQuery, EnergyStep};
use serde::Deserialize;

use crate::application::AppState;
use crate::energy::complete as completed;
use crate::web::handlers::upstream_error;

#[derive(Deserialize)]
pub(crate) struct Asked {
    kind: EnergyKind,
    flow: Option<EnergyFlow>,
    step: Option<EnergyStep>,
    meter: String,
    start: String,
    end: String,
}

pub(crate) async fn get_energy_history(
    State(state): State<AppState>,
    Query(asked): Query<Asked>,
) -> Response {
    let is_time = |text: &str| DateTime::parse_from_rfc3339(text).is_ok();
    let complete = match asked.kind {
        EnergyKind::Energy => asked.flow.is_some() && asked.step.is_some(),
        EnergyKind::Power => asked.flow.is_some() && asked.step.is_none(),
        EnergyKind::Storage => asked.flow.is_none() && asked.step.is_none(),
    };
    if !complete || asked.meter.is_empty() || !is_time(&asked.start) || !is_time(&asked.end) {
        return (StatusCode::BAD_REQUEST, "This cannot be asked for.").into_response();
    }
    let query = EnergyQuery {
        kind: asked.kind,
        flow: asked.flow,
        step: asked.step,
        meter: asked.meter,
        start: asked.start,
        end: asked.end,
    };
    let answer = state.home.energy_history(&query).await;
    let answered = answer.as_deref().unwrap_or_default();
    if let Some(points) = completed(&state.energy, &query, answered).await {
        return Json(points).into_response();
    }
    match answer {
        Ok(points) => Json(points).into_response(),
        Err(err) => upstream_error(err),
    }
}
