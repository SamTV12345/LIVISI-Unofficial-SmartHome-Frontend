//! The rules of the gateway.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use livisi_rules::{Rule, RuleError, Sources};
use serde_json::{Value, json};

use crate::application::AppState;

fn refused(error: RuleError) -> Response {
    let (status, message) = match error {
        RuleError::Invalid(problem) => (StatusCode::BAD_REQUEST, problem.to_owned()),
        RuleError::NotFound => (StatusCode::NOT_FOUND, "There is no such rule.".to_owned()),
        RuleError::Failed(problem) => (StatusCode::BAD_GATEWAY, problem),
    };
    (status, Json(json!({"error": message}))).into_response()
}

pub(crate) async fn get_rules(State(state): State<AppState>) -> Response {
    let (rules, sources, problems) = state.rules.current().await;
    let rules: Vec<Value> = rules
        .iter()
        .map(|(rule, doing)| {
            json!({
                "rule": rule,
                "holds": doing.holds,
                "actedAt": doing.acted_at,
                "error": doing.error,
            })
        })
        .collect();
    Json(json!({"rules": rules, "sources": sources, "problems": problems})).into_response()
}

/// Whether something already is so should not take a minute to find out.
fn look_now(state: &AppState) {
    let rules = state.rules.clone();
    tokio::spawn(async move { rules.check(Utc::now()).await });
}

pub(crate) async fn put_rule(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(rule): Json<Rule>,
) -> Response {
    let mut random = [0u8; 24];
    getrandom::fill(&mut random).expect("the system has randomness");
    let secret = random.iter().map(|byte| format!("{byte:02x}")).collect();
    match state.rules.put(Rule { id, ..rule }, secret).await {
        Ok(rule) => {
            look_now(&state);
            Json(rule).into_response()
        }
        Err(error) => refused(error),
    }
}

pub(crate) async fn delete_rule(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.rules.remove(&id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refused(error),
    }
}

pub(crate) async fn run_rule(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.rules.run(&id, Utc::now()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => refused(error),
    }
}

pub(crate) async fn put_rule_sources(
    State(state): State<AppState>,
    Json(sources): Json<Sources>,
) -> Response {
    match state.rules.put_sources(sources).await {
        Ok(()) => {
            look_now(&state);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => refused(error),
    }
}

/// Without a login: whoever knows the secret may run that one rule, and learns nothing else.
pub(crate) async fn call_webhook(
    State(state): State<AppState>,
    Path(secret): Path<String>,
) -> StatusCode {
    match state.rules.call(&secret, Utc::now()).await {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(RuleError::NotFound | RuleError::Invalid(_)) => StatusCode::NOT_FOUND,
        Err(RuleError::Failed(_)) => StatusCode::BAD_GATEWAY,
    }
}
