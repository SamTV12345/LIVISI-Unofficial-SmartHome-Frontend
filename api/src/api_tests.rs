//! The gateway as a client sees it: the real router, the real contexts and a
//! real Postgres, with the mock SHC (`livisi-shc-mock`) in place of the
//! controller. The mock checks every request the gateway sends to the SHC, so
//! each test also ends by asserting that the contract was kept.

use std::collections::HashMap;
use std::sync::Once;
use std::time::Duration;

use livisi_infrastructure::Database;
use livisi_shc_mock::{MockShc, PASSWORD, USERNAME};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::application::{Application, AuthSettings, BridgeSettings, Mode, Settings};
use crate::cli::Args;

const DATABASE: &str = "postgres://postgres:postgres@127.0.0.1:55002/postgres";

fn database_url() -> String {
    std::env::var("LIVISI_TEST_DATABASE_URL").unwrap_or_else(|_| DATABASE.to_string())
}

fn login_for_the_mock() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| unsafe {
        // The gateway reads the SHC login from the environment.
        std::env::set_var("USERNAME", USERNAME);
        std::env::set_var("PASSWORD", PASSWORD);
    });
}

/// A schema of its own, so tests do not see each other's events.
async fn fresh_schema() -> String {
    let schema = format!("g_{}", Uuid::now_v7().simple());
    Database::connect(&database_url())
        .expect("test database url")
        .client()
        .await
        .unwrap_or_else(|e| panic!("the test database is not reachable: {e}"))
        .batch_execute(&format!("create schema {schema}"))
        .await
        .expect("create the test schema");
    schema
}

fn url_in(schema: &str) -> String {
    let url = database_url();
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}options=-c%20search_path%3D{schema}")
}

/// A bridge that stays off, so that no test opens its port.
pub(crate) const BRIDGE_OFF: BridgeSettings = BridgeSettings {
    enabled_at_first: false,
    port: 0,
};

pub(crate) struct Options {
    pub args: Args,
    pub auth: HashMap<String, String>,
    pub schema: Option<String>,
    pub mock: Option<MockShc>,
    pub matter: BridgeSettings,
    pub radio_port: Option<u16>,
    pub sms_url: Option<String>,
    pub weather_url: Option<String>,
    pub prices_url: Option<String>,
    pub mode: Mode,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            args: Args {
                file: None,
                restore: false,
            },
            auth: HashMap::new(),
            schema: None,
            mock: None,
            matter: BRIDGE_OFF,
            radio_port: None,
            sms_url: None,
            // Nothing answers there, so that no test asks the internet.
            weather_url: Some("http://127.0.0.1:9".to_string()),
            prices_url: Some("http://127.0.0.1:9".to_string()),
            mode: Mode::Proxy,
        }
    }
}

pub(crate) struct Gateway {
    pub base: String,
    pub mock: MockShc,
    pub schema: String,
    pub http: reqwest::Client,
    server: ServerGuard,
}

struct ServerGuard(JoinHandle<()>);

impl Gateway {
    pub async fn start() -> Self {
        Self::start_with(Options::default()).await
    }

    pub async fn start_with(options: Options) -> Self {
        login_for_the_mock();
        let mock = match options.mock {
            Some(mock) => mock,
            None => MockShc::start().await,
        };
        let schema = match options.schema {
            Some(schema) => schema,
            None => fresh_schema().await,
        };
        let settings = Settings {
            mode: options.mode,
            base_url: mock.base_url(),
            listen: "127.0.0.1:0".to_string(),
            database_url: Some(url_in(&schema)),
            events_port: Some(mock.addr().port()),
            matter: options.matter,
            homekit: BRIDGE_OFF,
            radio_port: options.radio_port,
            sms_url: options.sms_url,
            weather_url: options.weather_url,
            prices_url: options.prices_url,
            auth: AuthSettings::Variables(options.auth),
        };
        let application = Application::build_with(options.args, settings, None)
            .await
            .unwrap_or_else(|err| panic!("the gateway does not start: {err}"));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = ServerGuard(application.serve_on(listener));
        Self {
            base,
            mock,
            schema,
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(20))
                .build()
                .unwrap(),
            server,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    pub async fn get(&self, path: &str) -> (u16, Value) {
        self.send(self.http.get(self.url(path))).await
    }

    pub async fn send(&self, request: reqwest::RequestBuilder) -> (u16, Value) {
        let response = request.send().await.expect("the gateway answers");
        let status = response.status().as_u16();
        let text = response.text().await.unwrap_or_default();
        let body = serde_json::from_str(&text).unwrap_or(Value::String(text));
        (status, body)
    }

    pub async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        self.send(self.http.post(self.url(path)).json(&body)).await
    }

    pub async fn put(&self, path: &str, body: Value) -> (u16, Value) {
        self.send(self.http.put(self.url(path)).json(&body)).await
    }

    pub async fn delete(&self, path: &str) -> (u16, Value) {
        self.send(self.http.delete(self.url(path))).await
    }

    pub async fn status_of(&self, path: &str) -> u16 {
        self.get(path).await.0
    }

    /// Until the gateway listens to the events of the SHC.
    pub async fn wait_for_socket(&self) {
        for _ in 0..100 {
            if self.mock.sockets_open() > 0 {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the gateway never connected to the SHC's event socket");
    }

    /// Waits until `check` holds for what `path` answers.
    pub async fn eventually(&self, path: &str, check: impl Fn(&Value) -> bool) -> Value {
        let mut last = Value::Null;
        for _ in 0..100 {
            last = self.get(path).await.1;
            if check(&last) {
                return last;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("{path} never reached the expected state, last: {last}");
    }

    /// Stops the server and gives back the mock and the schema for a restart.
    pub async fn stop(self) -> (MockShc, String) {
        self.server.0.abort();
        tokio::time::sleep(Duration::from_millis(100)).await;
        (self.mock, self.schema)
    }
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) fn basic(user: &str, password: &str) -> HashMap<String, String> {
    HashMap::from([
        ("AUTH_MODE".to_string(), "basic".to_string()),
        ("BASIC_USERNAME".to_string(), user.to_string()),
        ("BASIC_PASSWORD".to_string(), password.to_string()),
    ])
}

pub(crate) fn assert_ok(result: (u16, Value)) -> Value {
    assert_eq!(result.0, 200, "unexpected answer: {}", result.1);
    result.1
}

// ---- tests -------------------------------------------------------------

mod admin;
mod auth;
mod controller_restore;
mod exposure;
mod failures;
mod history;
mod mqtt;
mod notifications;
mod realtime;
mod receiver;
mod restore;
mod routes;
mod rules;
mod standalone;
mod startup;
mod ui;
mod watchdog;
mod writes;
