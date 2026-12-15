//! Runs the mock controller as a program, for end-to-end tests of the whole
//! gateway. `MOCK_SHC_ADDR` (default 127.0.0.1:19080) is the controller,
//! `MOCK_CONTROL_ADDR` (default 127.0.0.1:19081) lets a test steer it.

use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    routing::{get, post},
};
use livisi_shc_mock::MockShc;
use serde::Deserialize;
use serde_json::{Value, json};

type Shared = Arc<MockShc>;

#[derive(Deserialize)]
struct Failure {
    method: String,
    path: String,
    status: u16,
    #[serde(default)]
    body: Value,
    times: Option<usize>,
}

async fn event(State(mock): State<Shared>, Json(event): Json<Value>) -> Json<Value> {
    mock.push_event(event);
    Json(json!({"ok": true}))
}

async fn fail(State(mock): State<Shared>, Json(f): Json<Failure>) -> Json<Value> {
    mock.fail(&f.method, &f.path, f.status, f.body, f.times);
    Json(json!({"ok": true}))
}

async fn stop_failing(State(mock): State<Shared>) -> Json<Value> {
    mock.stop_failing();
    Json(json!({"ok": true}))
}

async fn expire_tokens(State(mock): State<Shared>) -> Json<Value> {
    mock.expire_tokens();
    Json(json!({"ok": true}))
}

async fn drop_sockets(State(mock): State<Shared>) -> Json<Value> {
    mock.drop_sockets();
    Json(json!({"ok": true}))
}

async fn set_status(State(mock): State<Shared>, Json(status): Json<Value>) -> Json<Value> {
    mock.set_status(status);
    Json(json!({"ok": true}))
}

async fn clear(State(mock): State<Shared>) -> Json<Value> {
    mock.clear_requests();
    Json(json!({"ok": true}))
}

async fn requests(State(mock): State<Shared>) -> Json<Value> {
    let list: Vec<Value> = mock
        .requests()
        .into_iter()
        .map(|r| json!({"method": r.method, "path": r.path, "query": r.query, "body": r.body}))
        .collect();
    Json(Value::Array(list))
}

async fn violations(State(mock): State<Shared>) -> Json<Value> {
    json!({"violations": mock.violations(), "sockets": mock.sockets_open()}).into()
}

#[tokio::main]
async fn main() {
    let shc = std::env::var("MOCK_SHC_ADDR").unwrap_or_else(|_| "127.0.0.1:19080".into());
    let control = std::env::var("MOCK_CONTROL_ADDR").unwrap_or_else(|_| "127.0.0.1:19081".into());
    let mock = Arc::new(MockShc::start_on(&shc).await);
    let app = Router::new()
        .route("/control/event", post(event))
        .route("/control/fail", post(fail))
        .route("/control/stop-failing", post(stop_failing))
        .route("/control/expire-tokens", post(expire_tokens))
        .route("/control/drop-sockets", post(drop_sockets))
        .route("/control/status", post(set_status))
        .route("/control/clear", post(clear))
        .route("/control/requests", get(requests))
        .route("/control/violations", get(violations))
        .with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind(&control)
        .await
        .unwrap_or_else(|err| panic!("cannot listen on {control}: {err}"));
    println!("mock SHC on http://{shc}, control on http://{control}");
    axum::serve(listener, app).await.expect("control server");
}
