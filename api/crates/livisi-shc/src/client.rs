use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue};

use crate::models::token::{Token, TokenRequest};
use livisi_home::domain::livisi_response_type::LivisResponseType;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/121.0.0.0 Safari/537.36";

struct Session {
    token: Token,
    http: reqwest::Client,
}

struct Inner {
    base_url: String,
    events_port: Option<u16>,
    session: RwLock<Option<Session>>,
}

/// The authenticated connection to one SHC. Cloning is cheap and shares the
/// session, so a token refresh is seen by every holder.
#[derive(Clone)]
pub struct ShcClient {
    inner: Arc<Inner>,
}

impl ShcClient {
    /// `base_url` is the SHC's address without a trailing path, e.g.
    /// `http://10.0.0.43:8080`.
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Inner {
                base_url: base_url.into(),
                events_port: None,
                session: RwLock::new(None),
            }),
        }
    }

    /// Connects the event socket to `port` instead of the port of the
    /// controller generation (8080 for SHC 1, 9090 for SHC 2). For tests and
    /// for a controller behind a port forward.
    pub fn with_events_port(self, port: u16) -> Self {
        Self {
            inner: Arc::new(Inner {
                base_url: self.inner.base_url.clone(),
                events_port: Some(port),
                session: RwLock::new(None),
            }),
        }
    }

    pub fn events_port(&self) -> Option<u16> {
        self.inner.events_port
    }

    pub fn base_url(&self) -> &str {
        &self.inner.base_url
    }

    /// The URL of a resource below the SHC's base url.
    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.inner.base_url, path)
    }

    /// An HTTP client that sends the session's token. Before the first
    /// [`authenticate`](Self::authenticate) it is a plain client, so requests
    /// fail upstream instead of panicking.
    pub fn http(&self) -> reqwest::Client {
        self.read_session(|session| session.map(|s| s.http.clone()))
            .unwrap_or_else(|| build_http(None))
    }

    /// The headers a request needs on top of the client defaults.
    pub fn auth_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        if let Some(value) = self
            .read_session(|session| session.map(|s| s.token.access_token.clone()))
            .and_then(|token| HeaderValue::from_str(&format!("Bearer {token}")).ok())
        {
            headers.insert(AUTHORIZATION, value);
        }
        headers
    }

    /// Asks the SHC for a fresh token without touching the session; used by
    /// the event socket, which needs a valid token on every reconnect.
    pub async fn request_token(&self) -> Result<Token, String> {
        let mut basic = HeaderMap::new();
        let credentials = general_purpose::STANDARD.encode("clientId:clientPass");
        basic.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {credentials}")).map_err(|e| e.to_string())?,
        );

        let response = reqwest::Client::new()
            .post(self.url("/auth/token"))
            .headers(basic)
            .json(&TokenRequest::default())
            .send()
            .await
            .map_err(|e| format!("Could not reach the SHC for a token: {e}"))?;

        match crate::api_lib::parse_json::<LivisResponseType<Token>>(response).await {
            Ok(LivisResponseType::Ok(token)) => Ok(token),
            Ok(LivisResponseType::Err(err)) => Err(format!("Livisi rejected token request: {err}")),
            Err(err) => Err(format!("Could not parse Livisi token response: {err}")),
        }
    }

    /// Logs in and replaces the session; later requests use the new token.
    pub async fn authenticate(&self) -> Result<(), String> {
        let token = self.request_token().await?;
        let http = build_http(Some(&token.access_token));
        *self
            .inner
            .session
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(Session { token, http });
        Ok(())
    }

    fn read_session<R>(&self, read: impl FnOnce(Option<&Session>) -> R) -> R {
        let guard = self
            .inner
            .session
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        read(guard.as_ref())
    }
}

fn build_http(token: Option<&str>) -> reqwest::Client {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    if let Some(value) = token.and_then(|t| HeaderValue::from_str(&format!("Bearer {t}")).ok()) {
        headers.insert(AUTHORIZATION, value);
    }
    reqwest::ClientBuilder::new()
        .default_headers(headers)
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(60))
        .build()
        .expect("the HTTP client configuration is static")
}
