//! A stand-in for the Livisi SmartHome Controller (SHC).
//!
//! It answers with the data of `fixtures/` (taken from a real controller),
//! keeps what the gateway writes, and records every request. It also *checks*
//! every request the way the real controller would:
//!
//! - the route must exist (method and path),
//! - everything but `/auth/token` needs a bearer token it has issued,
//! - `/auth/token` needs the client credentials and the configured user,
//! - bodies must be JSON and, where the API reference describes the entity,
//!   conform to its schema.
//!
//! Whatever does not hold is listed in [`MockShc::violations`], so a test can
//! end with [`MockShc::assert_clean`].

pub mod spec;

use std::collections::{BTreeMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// The user the mock lets in.
pub const USERNAME: &str = "admin";
pub const PASSWORD: &str = "shc-secret";

/// One request as the mock saw it.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    /// Header names in lower case.
    pub headers: BTreeMap<String, String>,
    pub body: Option<Value>,
}

impl Recorded {
    pub fn bearer(&self) -> Option<&str> {
        self.headers.get("authorization")?.strip_prefix("Bearer ")
    }
}

#[derive(Debug, Clone)]
struct Failure {
    method: String,
    path: String,
    status: u16,
    body: Value,
    /// How many more requests it applies to; `None` for all of them.
    remaining: Option<usize>,
}

struct Store {
    devices: Value,
    capabilities: Value,
    capability_states: Value,
    locations: Vec<Value>,
    messages: Vec<Value>,
    interactions: Vec<Value>,
    status: Value,
    userstorage: Value,
    email: Value,
    product: Value,
    hash: Value,
    home_setup: Value,
    relationship: Value,
    user: Value,
    usb_storage: Value,
    history: Value,
    /// What the camera took, the newest first.
    images: Vec<Value>,
    pictures_taken: usize,
    /// The plugins the resource server of the SHC hands out (`/resources/@bundle/custom/`).
    plugins: Vec<Value>,
}

fn fixture(source: &str) -> Value {
    serde_json::from_str(source).expect("fixtures are valid JSON")
}

fn array(source: &str) -> Vec<Value> {
    match fixture(source) {
        Value::Array(items) => items,
        _ => panic!("the fixture is not an array"),
    }
}

/// The smallest JPEG there is: one grey pixel.
const PICTURE: &str = "/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wgALCAABAAEBAREA/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/aAAgBAQABPxA=";

impl Store {
    /// The controller keeps what a camera took, with the newest first.
    fn take_picture(&mut self) {
        let number = self.pictures_taken;
        self.pictures_taken += 1;
        self.images.insert(
            0,
            json!({
                "id": format!("{:032x}", 0xf000 + number),
                "timestamp": format!("2026-12-25T10:{:02}:00Z", number % 60),
                "metadata": {"cameraId": "camera", "description": ""},
                "raw": PICTURE
            }),
        );
    }

    fn load() -> Self {
        Self {
            devices: fixture(include_str!("../fixtures/devices.json")),
            capabilities: fixture(include_str!("../fixtures/capabilities.json")),
            capability_states: fixture(include_str!("../fixtures/capability_states.json")),
            locations: array(include_str!("../fixtures/locations.json")),
            messages: array(include_str!("../fixtures/messages.json")),
            interactions: array(include_str!("../fixtures/interactions.json")),
            status: fixture(include_str!("../fixtures/status.json")),
            userstorage: fixture(include_str!("../fixtures/userstorage.json")),
            email: fixture(include_str!("../fixtures/email_settings.json")),
            product: fixture(include_str!("../fixtures/product.json")),
            hash: fixture(include_str!("../fixtures/hash.json")),
            home_setup: fixture(include_str!("../fixtures/home_setup.json")),
            relationship: fixture(include_str!("../fixtures/relationship.json")),
            user: fixture(include_str!("../fixtures/user.json")),
            usb_storage: fixture(include_str!("../fixtures/usb_storage.json")),
            history: fixture(include_str!("../fixtures/capability_history.json")),
            images: Vec::new(),
            pictures_taken: 0,
            plugins: Vec::new(),
        }
    }
}

/// What the event socket tells its connections.
#[derive(Clone)]
enum Push {
    Event(String),
    DropConnections,
}

struct Inner {
    requests: Vec<Recorded>,
    violations: Vec<String>,
    tokens: HashSet<String>,
    issued: u64,
    socket_tokens: Vec<String>,
    sockets_open: usize,
    failures: Vec<Failure>,
    store: Store,
    created: u64,
    password: String,
}

struct Shared {
    inner: Mutex<Inner>,
    push: broadcast::Sender<Push>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct MockShc {
    addr: SocketAddr,
    shared: Arc<Shared>,
    task: Option<JoinHandle<()>>,
}

impl MockShc {
    /// Starts on a free port of 127.0.0.1.
    pub async fn start() -> Self {
        Self::start_on("127.0.0.1:0").await
    }

    pub async fn start_on(address: &str) -> Self {
        let listener = TcpListener::bind(address)
            .await
            .unwrap_or_else(|err| panic!("the mock SHC cannot listen on {address}: {err}"));
        let addr = listener
            .local_addr()
            .expect("a bound listener has an address");
        let (push, _) = broadcast::channel(64);
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                requests: Vec::new(),
                violations: Vec::new(),
                tokens: HashSet::new(),
                issued: 0,
                socket_tokens: Vec::new(),
                sockets_open: 0,
                failures: Vec::new(),
                store: Store::load(),
                created: 0,
                password: PASSWORD.to_string(),
            }),
            push,
        });
        let app = Router::new()
            .route("/events", get(events))
            .fallback(handle)
            .with_state(shared.clone());
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Self {
            addr,
            shared,
            task: Some(task),
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Every request so far, oldest first.
    pub fn requests(&self) -> Vec<Recorded> {
        self.shared.lock().requests.clone()
    }

    /// The requests to `path` with `method`.
    pub fn requests_to(&self, method: &str, path: &str) -> Vec<Recorded> {
        self.requests()
            .into_iter()
            .filter(|r| r.method == method && r.path == path)
            .collect()
    }

    pub fn clear_requests(&self) {
        self.shared.lock().requests.clear();
    }

    /// Everything the gateway did that the real controller would reject.
    pub fn violations(&self) -> Vec<String> {
        self.shared.lock().violations.clone()
    }

    pub fn assert_clean(&self) {
        let violations = self.violations();
        assert!(
            violations.is_empty(),
            "the gateway broke the SHC contract:\n  {}",
            violations.join("\n  ")
        );
    }

    /// The tokens the mock has handed out, oldest first.
    pub fn tokens_issued(&self) -> u64 {
        self.shared.lock().issued
    }

    /// The tokens the event socket was opened with.
    pub fn socket_tokens(&self) -> Vec<String> {
        self.shared.lock().socket_tokens.clone()
    }

    pub fn sockets_open(&self) -> usize {
        self.shared.lock().sockets_open
    }

    /// Makes every request to `method path` answer `status` with `body`,
    /// for the next `times` requests or, with `None`, from now on.
    pub fn fail(&self, method: &str, path: &str, status: u16, body: Value, times: Option<usize>) {
        self.shared.lock().failures.push(Failure {
            method: method.to_string(),
            path: path.to_string(),
            status,
            body,
            remaining: times,
        });
    }

    /// Makes every authenticated request answer `status` with an error body.
    pub fn fail_everything(&self, status: u16) {
        self.shared.lock().failures.push(Failure {
            method: "*".to_string(),
            path: "*".to_string(),
            status,
            body: json!({"errorcode": 1001, "description": "unavailable", "messages": []}),
            remaining: None,
        });
    }

    pub fn stop_failing(&self) {
        self.shared.lock().failures.clear();
    }

    /// Changes the password the mock accepts, as a user would on the controller.
    pub fn set_password(&self, password: &str) {
        self.shared.lock().password = password.to_string();
    }

    /// Forgets every token, so the next request with an old one is rejected.
    pub fn expire_tokens(&self) {
        self.shared.lock().tokens.clear();
    }

    /// Sends `event` to every connected event socket.
    pub fn push_event(&self, event: Value) {
        let _ = self.shared.push.send(Push::Event(event.to_string()));
    }

    /// Sends text that is not an event.
    pub fn push_raw(&self, text: &str) {
        let _ = self.shared.push.send(Push::Event(text.to_string()));
    }

    /// Closes every event socket, as a restarting controller would.
    pub fn drop_sockets(&self) {
        let _ = self.shared.push.send(Push::DropConnections);
    }

    /// Replaces what the mock answers for `/status`.
    pub fn set_status(&self, status: Value) {
        self.shared.lock().store.status = status;
    }

    pub fn devices(&self) -> Value {
        self.shared.lock().store.devices.clone()
    }

    /// Replaces the plugins the resource server hands out; each has `id`, `type`, `version`,
    /// `localization` and `content`, as in the real bundle.
    pub fn set_plugins(&self, plugins: Vec<Value>) {
        self.shared.lock().store.plugins = plugins;
    }

    pub fn capabilities(&self) -> Value {
        self.shared.lock().store.capabilities.clone()
    }

    pub fn set_capabilities(&self, capabilities: Value) {
        self.shared.lock().store.capabilities = capabilities;
    }

    pub fn set_devices(&self, devices: Value) {
        self.shared.lock().store.devices = devices;
    }

    pub fn locations(&self) -> Vec<Value> {
        self.shared.lock().store.locations.clone()
    }

    pub fn messages(&self) -> Vec<Value> {
        self.shared.lock().store.messages.clone()
    }

    pub fn interactions(&self) -> Vec<Value> {
        self.shared.lock().store.interactions.clone()
    }

    pub fn home_setup(&self) -> Value {
        self.shared.lock().store.home_setup.clone()
    }

    pub fn email(&self) -> Value {
        self.shared.lock().store.email.clone()
    }

    /// Stops listening, so connecting fails.
    pub fn shutdown(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

impl Drop for MockShc {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// PNG signature plus bytes that are not valid UTF-8, so a test notices an asset read as text.
pub const MOCK_PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0xff, 0xfe, 0x00, 0x80,
];

/// Three days of a meter with two tariffs, the newest first as the controller sends them; only on the first page.
fn energy_rows(kind: &str, query: Option<&str>) -> Value {
    let first = query.is_some_and(|query| query.split('&').any(|pair| pair == "page=1"));
    let mut rows = Vec::new();
    for day in [24, 23, 22].into_iter().filter(|_| first) {
        let time = format!("2026-12-{day}T23:00:00");
        if kind == "energy" {
            rows.push(json!({"ti": time, "vl": 3.5, "cv": 1.05, "tt": 1}));
            rows.push(json!({"ti": time, "vl": 1.5, "cv": 0.3, "tt": 2}));
        } else {
            rows.push(json!({"ti": time, "vl": day * 100}));
        }
    }
    json!([{"data": rows}])
}

/// The answer a test asked for with [`MockShc::fail`], if it asked for one here.
fn asked_to_fail(inner: &mut Inner, method: &Method, path: &str) -> Option<Response> {
    let index = inner.failures.iter().position(|f| {
        (f.method == "*" || f.method == method.as_str()) && (f.path == "*" || f.path == path)
    })?;
    let failure = inner.failures[index].clone();
    if let Some(remaining) = inner.failures[index].remaining.as_mut() {
        *remaining -= 1;
        if *remaining == 0 {
            inner.failures.remove(index);
        }
    }
    Some(json_response(failure.status, failure.body))
}

/// The plugin part of the resource server: a hash that changes with the plugins, the index of
/// the available plugins and the bundles asked for by `id=<plugin>@<version>`.
fn plugin_resource(plugins: &[Value], segments: &[&str], query: Option<&str>) -> Option<Response> {
    let field = |plugin: &Value, name: &str| plugin[name].as_str().unwrap_or_default().to_string();
    match segments {
        ["resources", "hash"] => {
            let sum: u64 = plugins
                .iter()
                .map(|plugin| plugin.to_string().bytes().map(u64::from).sum::<u64>())
                .sum();
            Some(json_response(200, json!({"hash": format!("{sum:08x}")})))
        }
        ["resources"] if !plugins.is_empty() => {
            let mut index = serde_json::Map::new();
            for plugin in plugins {
                index.insert(
                    field(plugin, "id"),
                    json!({"type": field(plugin, "type"), "versions": {field(plugin, "version"): {}}}),
                );
            }
            Some(json_response(200, Value::Object(index)))
        }
        ["resources", "@bundle", "custom"] => {
            let wanted: Vec<&str> = query
                .unwrap_or_default()
                .split('&')
                .filter_map(|pair| pair.strip_prefix("id="))
                .collect();
            let found: Vec<Value> = plugins
                .iter()
                .filter(|plugin| {
                    wanted.contains(
                        &format!("{}@{}", field(plugin, "id"), field(plugin, "version")).as_str(),
                    )
                })
                .cloned()
                .collect();
            Some(json_response(200, Value::Array(found)))
        }
        _ => None,
    }
}

fn json_response(status: u16, body: Value) -> Response {
    (
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        [("content-type", "application/json")],
        body.to_string(),
    )
        .into_response()
}

fn livisi_error(status: u16, code: i32, description: &str) -> Response {
    json_response(
        status,
        json!({ "errorcode": code, "description": description, "messages": [] }),
    )
}

fn violate(inner: &mut Inner, what: String) {
    inner.violations.push(what);
}

fn conforms(inner: &mut Inner, what: &str, file: &str, schema: &str, body: &Value) {
    let validator = spec::schema(file, schema);
    for error in spec::errors(&validator, body) {
        violate(inner, format!("{what}: {error}"));
    }
}

/// The routes of the SHC as the gateway uses them.
fn known_route(method: &Method, segments: &[&str]) -> bool {
    use Method as M;
    match (method, segments) {
        (&M::POST, ["auth", "token"]) => true,
        // Icons and other static files of the controller; they need no token.
        (&M::GET, ["images", ..] | ["resources", ..]) => true,
        (
            &M::GET,
            ["status"]
            | ["device"]
            | ["device", "states"]
            | ["capability"]
            | ["capability", "states"]
            | ["location"]
            | ["message"]
            | ["interaction"]
            | ["product"]
            | ["product", "hash"]
            | ["product", "add", _]
            | ["userstorage"]
            | ["email", "settings"]
            | ["email", "test"]
            | ["home", "setup"]
            | ["relationship"]
            | ["user"]
            | ["unmount"]
            | ["usb_storage"]
            | ["data", "capability", ..]
            | ["data", "utility", "energy" | "power", _]
            | ["data", "utility", "storage"]
            | ["data", "image", "thumbnail"]
            | ["data", "image", _, "raw"],
        ) => true,
        (&M::DELETE, ["data", "image", _]) => true,
        (&M::PUT, ["email", "settings"] | ["home", "setup"]) => true,
        (&M::GET | &M::PUT | &M::DELETE, ["device", _]) | (&M::POST, ["device"]) => true,
        (&M::GET | &M::PUT, ["capability", _]) => true,
        (&M::POST, ["action"] | ["location"]) => true,
        (&M::GET | &M::PUT | &M::DELETE, ["location", _]) => true,
        (&M::GET | &M::PUT | &M::DELETE, ["message", _]) => true,
        (&M::GET | &M::PUT | &M::DELETE, ["interaction", _]) => true,
        (&M::POST, ["interaction"]) => true,
        (&M::POST, ["interaction", _, "trigger" | "execute"]) => true,
        _ => false,
    }
}

async fn handle(State(shared): State<Arc<Shared>>, request: Request<Body>) -> Response {
    let (parts, body) = request.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.unwrap_or_default();
    let path = parts.uri.path().to_string();
    let mut headers = BTreeMap::new();
    for (name, value) in &parts.headers {
        headers.insert(
            name.as_str().to_string(),
            value.to_str().unwrap_or("<binary>").to_string(),
        );
    }
    let parsed: Option<Value> = if bytes.is_empty() {
        None
    } else {
        serde_json::from_slice(&bytes).ok()
    };

    let mut guard = shared.lock();
    let inner = &mut *guard;
    let what = format!("{} {}", parts.method, path);
    inner.requests.push(Recorded {
        method: parts.method.to_string(),
        path: path.clone(),
        query: parts.uri.query().map(str::to_string),
        headers: headers.clone(),
        body: parsed.clone(),
    });

    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if !known_route(&parts.method, &segments) {
        violate(inner, format!("{what}: the SHC has no such route"));
        return livisi_error(404, 3000, "no such route");
    }

    if !bytes.is_empty() && parsed.is_none() {
        violate(inner, format!("{what}: the body is not JSON"));
        return livisi_error(400, 1004, "invalid body");
    }
    if parsed.is_some()
        && !headers
            .get("content-type")
            .is_some_and(|v| v.starts_with("application/json"))
    {
        violate(
            inner,
            format!("{what}: a JSON body without content-type application/json"),
        );
    }

    if segments.first() == Some(&"resources")
        && let Some(response) = plugin_resource(&inner.store.plugins, &segments, parts.uri.query())
    {
        return response;
    }

    if matches!(segments.first(), Some(&"images" | &"resources")) {
        if let Some(response) = asked_to_fail(inner, &parts.method, &path) {
            return response;
        }
        if path.ends_with(".png") {
            return (
                StatusCode::OK,
                [("content-type", "image/png")],
                MOCK_PNG.to_vec(),
            )
                .into_response();
        }
        return (
            StatusCode::OK,
            [("content-type", "image/svg+xml")],
            format!("<svg xmlns=\"http://www.w3.org/2000/svg\"><!-- {path} --></svg>"),
        )
            .into_response();
    }

    if segments == ["auth", "token"] {
        return issue_token(inner, &what, &headers, parsed.as_ref());
    }

    let bearer = headers
        .get("authorization")
        .and_then(|v| v.strip_prefix("Bearer "));
    if !bearer.is_some_and(|token| inner.tokens.contains(token)) {
        violate(inner, format!("{what}: no valid bearer token"));
        return livisi_error(401, 2003, "unauthorized");
    }
    if !headers
        .get("accept")
        .is_some_and(|v| v.contains("application/json") || v.contains("*/*"))
    {
        violate(inner, format!("{what}: no Accept header for JSON"));
    }

    if let Some(response) = asked_to_fail(inner, &parts.method, &path) {
        return response;
    }

    route(
        inner,
        &what,
        &parts.method,
        &segments,
        parsed,
        parts.uri.query(),
    )
}

fn issue_token(
    inner: &mut Inner,
    what: &str,
    headers: &BTreeMap<String, String>,
    body: Option<&Value>,
) -> Response {
    let expected = format!("Basic {}", STANDARD.encode("clientId:clientPass"));
    if headers.get("authorization") != Some(&expected) {
        violate(
            inner,
            format!("{what}: the client credentials are not clientId:clientPass"),
        );
        return livisi_error(401, 2003, "unknown client");
    }
    let Some(body) = body else {
        violate(inner, format!("{what}: no body"));
        return livisi_error(400, 1004, "no body");
    };
    if body.get("grant_type") != Some(&json!("password")) {
        violate(inner, format!("{what}: grant_type is not password"));
    }
    if body.get("username") != Some(&json!(USERNAME))
        || body.get("password") != Some(&json!(inner.password))
    {
        // A wrong login is a test scenario, not a gateway bug.
        return livisi_error(401, 2007, "wrong username or password");
    }
    inner.issued += 1;
    let token = format!("token-{}", inner.issued);
    inner.tokens.insert(token.clone());
    json_response(
        200,
        json!({
            "access_token": token,
            "expires_in": 3600,
            "refresh_token": format!("refresh-{}", inner.issued),
            "token_type": "Bearer",
            "created_at": 1_700_000_000u64 + inner.issued
        }),
    )
}

fn id_of(value: &Value) -> Option<&str> {
    value.get("id").and_then(Value::as_str)
}

fn route(
    inner: &mut Inner,
    what: &str,
    method: &Method,
    segments: &[&str],
    body: Option<Value>,
    query: Option<&str>,
) -> Response {
    use Method as M;
    match (method, segments) {
        (&M::GET, ["status"]) => json_response(200, inner.store.status.clone()),
        (&M::GET, ["device"]) => json_response(200, inner.store.devices.clone()),
        (&M::POST, ["device"]) => {
            let Some(device) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "device", "device", &device);
            let mut stored = device.clone();
            // The controller sets up what a state of the user's own can do by itself.
            if device["type"] == "VariableActuator" {
                let capability = format!("{:032x}", 0xca00 + inner.created);
                inner.created += 1;
                stored["capabilities"] = json!([format!("/capability/{capability}")]);
                if let Some(capabilities) = inner.store.capabilities.as_array_mut() {
                    capabilities.push(json!({
                        "id": capability,
                        "type": "BooleanStateActuator",
                        "device": format!("/device/{}", id_of(&device).unwrap_or_default()),
                        "config": {"activityLogActive": true, "name": "Boolean State Actuator"}
                    }));
                }
                if let Some(states) = inner.store.capability_states.as_array_mut() {
                    states.push(json!({
                        "id": capability,
                        "state": {"value": {"value": false, "lastChanged": "1970-01-01T00:00:00Z"}}
                    }));
                }
            }
            if let Some(devices) = inner.store.devices.as_array_mut() {
                devices.push(stored);
            }
            json_response(200, device)
        }
        (&M::GET, ["device", id]) if *id != "states" => {
            let found = inner
                .store
                .devices
                .as_array()
                .and_then(|devices| devices.iter().find(|d| id_of(d) == Some(id)));
            match found {
                Some(device) => json_response(200, device.clone()),
                None => livisi_error(404, 3000, "no such device"),
            }
        }
        (&M::PUT, ["device", id]) => {
            let Some(device) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "device", "device", &device);
            match inner
                .store
                .devices
                .as_array_mut()
                .and_then(|devices| devices.iter_mut().find(|d| id_of(d) == Some(id)))
            {
                Some(slot) => {
                    *slot = device.clone();
                    json_response(200, device)
                }
                None => livisi_error(404, 3000, "no such device"),
            }
        }
        (&M::DELETE, ["device", id]) => {
            let removed = inner.store.devices.as_array_mut().and_then(|devices| {
                devices
                    .iter()
                    .position(|d| id_of(d) == Some(id))
                    .map(|index| devices.remove(index))
            });
            match removed {
                Some(device) => json_response(200, device),
                None => livisi_error(404, 3000, "no such device"),
            }
        }
        (&M::GET, ["device", "states"]) => {
            let states: Vec<Value> = inner
                .store
                .capability_states
                .as_array()
                .cloned()
                .unwrap_or_default();
            json_response(200, Value::Array(states))
        }
        (&M::GET, ["capability"]) => json_response(200, inner.store.capabilities.clone()),
        (&M::GET, ["capability", "states"]) => {
            json_response(200, inner.store.capability_states.clone())
        }
        (&M::GET, ["capability", id]) => {
            match inner
                .store
                .capabilities
                .as_array()
                .and_then(|all| all.iter().find(|c| id_of(c) == Some(id)))
            {
                Some(capability) => json_response(200, capability.clone()),
                None => livisi_error(404, 3000, "no such capability"),
            }
        }
        (&M::PUT, ["capability", id]) => {
            let Some(capability) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "capability", "capability", &capability);
            match inner
                .store
                .capabilities
                .as_array_mut()
                .and_then(|all| all.iter_mut().find(|c| id_of(c) == Some(id)))
            {
                Some(slot) => {
                    *slot = capability.clone();
                    json_response(200, capability)
                }
                None => livisi_error(404, 3000, "no such capability"),
            }
        }
        (&M::GET, ["data", "capability", ..]) => json_response(200, inner.store.history.clone()),
        (&M::GET, ["data", "utility", kind, ..]) => json_response(200, energy_rows(kind, query)),
        (&M::GET, ["data", "image", "thumbnail"]) => {
            let small = |image: &Value| json!({"id": image["id"], "timestamp": image["timestamp"], "metadata": image["metadata"], "thumbnail": image["raw"]});
            json_response(200, inner.store.images.iter().map(small).collect())
        }
        (&M::GET, ["data", "image", id, "raw"]) => {
            match inner.store.images.iter().find(|image| image["id"] == **id) {
                Some(image) => json_response(200, image.clone()),
                None => livisi_error(404, 3000, "no such image"),
            }
        }
        (&M::DELETE, ["data", "image", id]) => {
            inner.store.images.retain(|image| image["id"] != **id);
            (StatusCode::OK, "").into_response()
        }
        (&M::GET, ["userstorage"]) => json_response(200, inner.store.userstorage.clone()),
        (&M::GET, ["product"]) => json_response(200, inner.store.product.clone()),
        (&M::GET, ["product", "add", _]) => json_response(200, json!({})),
        (&M::GET, ["product", "hash"]) => json_response(200, inner.store.hash.clone()),
        (&M::GET, ["home", "setup"]) => json_response(200, inner.store.home_setup.clone()),
        (&M::PUT, ["home", "setup"]) => {
            let Some(body) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            inner.store.home_setup = body;
            (StatusCode::OK, "").into_response()
        }
        (&M::GET, ["relationship"]) => json_response(200, inner.store.relationship.clone()),
        (&M::GET, ["user"]) => json_response(200, inner.store.user.clone()),
        (&M::GET, ["usb_storage"]) => json_response(200, inner.store.usb_storage.clone()),
        (&M::GET, ["unmount"]) => {
            inner.store.usb_storage = json!({ "external_storage": false });
            (StatusCode::OK, "unmounted").into_response()
        }
        (&M::GET, ["email", "settings"]) => json_response(200, inner.store.email.clone()),
        (&M::GET, ["email", "test"]) => json_response(200, json!({ "result": "sent" })),
        (&M::PUT, ["email", "settings"]) => {
            let Some(body) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            for key in [
                "server_address",
                "server_port_number",
                "email_username",
                "email_password",
                "recipient_list",
                "notifications_device_unreachable",
                "notification_device_low_battery",
            ] {
                if body.get(key).is_none() {
                    violate(inner, format!("{what}: the email settings lack {key}"));
                }
            }
            inner.store.email = body;
            StatusCode::NO_CONTENT.into_response()
        }

        (&M::GET, ["location"]) => json_response(200, Value::Array(inner.store.locations.clone())),
        (&M::GET, ["location", id]) => {
            match inner.store.locations.iter().find(|l| id_of(l) == Some(id)) {
                Some(found) => json_response(200, found.clone()),
                None => livisi_error(404, 3000, "no such location"),
            }
        }
        (&M::POST, ["location"]) => {
            let Some(mut location) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "location", "location", &location);
            inner.created += 1;
            location["id"] = json!(format!("created-location-{}", inner.created));
            inner.store.locations.push(location.clone());
            json_response(200, location)
        }
        (&M::PUT, ["location", id]) => {
            let Some(location) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "location", "location", &location);
            match inner
                .store
                .locations
                .iter_mut()
                .find(|l| id_of(l) == Some(id))
            {
                Some(slot) => {
                    *slot = location.clone();
                    json_response(200, location)
                }
                None => livisi_error(404, 3000, "no such location"),
            }
        }
        (&M::DELETE, ["location", id]) => {
            match inner
                .store
                .locations
                .iter()
                .position(|l| id_of(l) == Some(id))
            {
                Some(index) => json_response(200, inner.store.locations.remove(index)),
                None => livisi_error(404, 3000, "no such location"),
            }
        }

        (&M::GET, ["message"]) => json_response(200, Value::Array(inner.store.messages.clone())),
        (&M::GET, ["message", id]) => {
            match inner.store.messages.iter().find(|m| id_of(m) == Some(id)) {
                Some(found) => json_response(200, found.clone()),
                None => livisi_error(404, 3000, "no such message"),
            }
        }
        (&M::PUT, ["message", id]) => {
            let Some(body) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            if !body.get("read").is_some_and(Value::is_boolean) {
                violate(inner, format!("{what}: the body has no boolean read"));
            }
            match inner
                .store
                .messages
                .iter_mut()
                .find(|m| id_of(m) == Some(id))
            {
                Some(slot) => {
                    slot["read"] = body["read"].clone();
                    json_response(200, slot.clone())
                }
                None => livisi_error(404, 3000, "no such message"),
            }
        }
        (&M::DELETE, ["message", id]) => {
            match inner
                .store
                .messages
                .iter()
                .position(|m| id_of(m) == Some(id))
            {
                Some(index) => {
                    inner.store.messages.remove(index);
                    StatusCode::NO_CONTENT.into_response()
                }
                None => livisi_error(404, 3000, "no such message"),
            }
        }

        (&M::GET, ["interaction"]) => {
            json_response(200, Value::Array(inner.store.interactions.clone()))
        }
        (&M::GET, ["interaction", id]) => {
            match inner
                .store
                .interactions
                .iter()
                .find(|i| id_of(i) == Some(id))
            {
                Some(found) => json_response(200, found.clone()),
                None => livisi_error(404, 3000, "no such interaction"),
            }
        }
        (&M::PUT, ["interaction", id]) => {
            let Some(interaction) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "interaction", "interaction", &interaction);
            match inner
                .store
                .interactions
                .iter_mut()
                .find(|i| id_of(i) == Some(id))
            {
                Some(slot) => {
                    *slot = interaction.clone();
                    json_response(200, interaction)
                }
                None => livisi_error(404, 3000, "no such interaction"),
            }
        }
        (&M::POST, ["interaction"]) => {
            let Some(mut interaction) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "interaction", "interaction", &interaction);
            inner.created += 1;
            interaction["id"] = json!(format!("created-interaction-{}", inner.created));
            inner.store.interactions.push(interaction.clone());
            json_response(200, interaction)
        }
        (&M::DELETE, ["interaction", id]) => {
            let before = inner.store.interactions.len();
            inner
                .store
                .interactions
                .retain(|interaction| id_of(interaction) != Some(id));
            if inner.store.interactions.len() == before {
                livisi_error(404, 3000, "no such interaction")
            } else {
                (StatusCode::NO_CONTENT, "").into_response()
            }
        }
        // The reference documents no way to run an interaction; the real
        // controller is not known to have one, so these are refused and the
        // gateway falls back to /action.
        (&M::POST, ["interaction", _, "trigger" | "execute"]) => {
            livisi_error(404, 3000, "no such route")
        }

        (&M::POST, ["action"]) => {
            let Some(action) = body else {
                violate(inner, format!("{what}: no body"));
                return livisi_error(400, 1004, "no body");
            };
            conforms(inner, what, "action", "action", &action);
            for key in ["type", "namespace", "target"] {
                if !action.get(key).is_some_and(Value::is_string) {
                    return livisi_error(400, 3001, &format!("the action has no {key}"));
                }
            }
            if action["type"] == "TakeSnapshot" {
                inner.store.take_picture();
            }
            json_response(
                200,
                json!({
                    "type": action["type"],
                    "resultCode": "Success",
                    "target": action["target"],
                    "namespace": action["namespace"],
                    "properties": {}
                }),
            )
        }
        _ => livisi_error(404, 3000, "no such route"),
    }
}

async fn events(
    State(shared): State<Arc<Shared>>,
    Query(query): Query<BTreeMap<String, String>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let _ = headers;
    let token = query.get("token").cloned().unwrap_or_default();
    {
        let mut inner = shared.lock();
        inner.requests.push(Recorded {
            method: "GET".to_string(),
            path: "/events".to_string(),
            query: Some(format!("token={token}")),
            headers: BTreeMap::new(),
            body: None,
        });
        if !inner.tokens.contains(&token) {
            violate(
                &mut inner,
                "GET /events: no valid token in the query".to_string(),
            );
            return livisi_error(401, 2003, "unauthorized");
        }
        inner.socket_tokens.push(token);
    }
    ws.on_upgrade(move |socket| socket_session(socket, shared))
}

async fn socket_session(mut socket: WebSocket, shared: Arc<Shared>) {
    let mut push = shared.push.subscribe();
    shared.lock().sockets_open += 1;
    loop {
        tokio::select! {
            message = push.recv() => match message {
                Ok(Push::Event(text)) => {
                    if socket.send(Message::Text(text.into())).await.is_err() {
                        break;
                    }
                }
                Ok(Push::DropConnections) | Err(broadcast::error::RecvError::Closed) => break,
                Err(broadcast::error::RecvError::Lagged(_)) => {}
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
        }
    }
    let _ = socket.send(Message::Close(None)).await;
    let mut inner = shared.lock();
    inner.sockets_open = inner.sockets_open.saturating_sub(1);
}
