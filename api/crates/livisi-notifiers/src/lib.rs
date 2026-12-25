//! Sending a notification: for sentry mode through Telegram or a webhook, for messages as web push
//! or SMS.

mod sms;
mod web_push;

pub use sms::SevenSms;
pub use web_push::WebPush;

/// Goes where it was told and nowhere else.
fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|err| format!("Could not build the HTTP client: {err}"))
}

/// The [`Notifier`] port, over HTTP.
#[derive(Clone)]
pub struct HttpNotifier {
    client: reqwest::Client,
}

impl HttpNotifier {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|err| format!("Could not build the HTTP client: {}", err))?;
        Ok(Self { client })
    }
}

#[async_trait]
impl Notifier for HttpNotifier {
    async fn send(
        &self,
        provider: &NotificationProviderConfig,
        alert: &SentryAlert,
    ) -> Result<(), SendError> {
        send(&self.client, provider, alert).await
    }
}

use serde::Serialize;
use serde_json::json;

use async_trait::async_trait;
use livisi_sentry::application::{Notifier, SendError};
use livisi_sentry::domain::{
    NotificationProviderConfig, SentryAlert, TelegramProviderConfig, WebhookProviderConfig,
};

#[derive(Serialize, Debug, Clone)]
pub struct NotificationPayload {
    pub event: &'static str,
    pub provider: &'static str,
    pub text: String,
    pub device_id: String,
    pub device_name: String,
    pub location_name: Option<String>,
    pub is_open: bool,
    pub occurred_at: String,
}

impl NotificationPayload {
    fn from_alert(provider: &'static str, alert: &SentryAlert) -> Self {
        Self {
            event: "sentry_sensor_changed",
            provider,
            text: alert.text(),
            device_id: alert.device_id.clone(),
            device_name: alert.device_name.clone(),
            location_name: alert.location_name.clone(),
            is_open: alert.is_open,
            occurred_at: alert.occurred_at.clone(),
        }
    }
}

async fn send(
    client: &reqwest::Client,
    provider: &NotificationProviderConfig,
    alert: &SentryAlert,
) -> Result<(), SendError> {
    let payload = NotificationPayload::from_alert(provider.provider_name(), alert);
    match provider {
        NotificationProviderConfig::Telegram(config) => {
            send_telegram(client, config, &payload).await
        }
        NotificationProviderConfig::Webhook(config) => send_webhook(client, config, &payload).await,
    }
}

async fn send_telegram(
    client: &reqwest::Client,
    config: &TelegramProviderConfig,
    payload: &NotificationPayload,
) -> Result<(), SendError> {
    let endpoint = format!(
        "https://api.telegram.org/bot{}/sendMessage",
        config.bot_token
    );
    let response = client
        .post(endpoint)
        .json(&build_telegram_body(config, payload))
        .send()
        .await
        .map_err(|err| {
            SendError::Retryable(format!("Could not send Telegram notification: {err}"))
        })?;
    check(response, "Telegram").await
}

async fn send_webhook(
    client: &reqwest::Client,
    config: &WebhookProviderConfig,
    payload: &NotificationPayload,
) -> Result<(), SendError> {
    let mut request = client.post(&config.url).json(payload);
    if !config.bearer_token.trim().is_empty() {
        request = request.bearer_auth(&config.bearer_token);
    }
    let response = request.send().await.map_err(|err| {
        SendError::Retryable(format!("Could not send webhook notification: {err}"))
    })?;
    check(response, "Webhook").await
}

async fn check(response: reqwest::Response, provider: &str) -> Result<(), SendError> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body = response.text().await.unwrap_or_default();
    let message = format!("{provider} notification failed with status {status}: {body}");
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        Err(SendError::Retryable(message))
    } else {
        Err(SendError::Permanent(message))
    }
}

fn build_telegram_body(
    config: &TelegramProviderConfig,
    payload: &NotificationPayload,
) -> serde_json::Value {
    let mut body = serde_json::Map::new();
    body.insert("chat_id".to_string(), json!(config.chat_id));
    body.insert("text".to_string(), json!(payload.text));

    if let Some(message_thread_id) = config.message_thread_id {
        body.insert("message_thread_id".to_string(), json!(message_thread_id));
    }

    serde_json::Value::Object(body)
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    /// A webhook receiver answering every request with `status`; returns its
    /// url and the raw requests it got.
    async fn webhook(status: u16) -> (String, tokio::sync::mpsc::UnboundedReceiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/hook", listener.local_addr().unwrap());
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let mut buffer = vec![0u8; 8192];
                let read = stream.read(&mut buffer).await.unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buffer[..read]).into_owned());
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            }
        });
        (url, rx)
    }

    fn alert() -> SentryAlert {
        SentryAlert {
            device_id: "door".to_string(),
            device_name: "Front Door".to_string(),
            location_name: Some("Entrance".to_string()),
            is_open: true,
            occurred_at: "2024-01-02T00:00:00Z".to_string(),
            message: None,
        }
    }

    fn provider(url: String) -> NotificationProviderConfig {
        NotificationProviderConfig::Webhook(WebhookProviderConfig {
            url,
            bearer_token: "secret".to_string(),
        })
    }

    #[tokio::test]
    async fn a_webhook_gets_the_payload_with_its_bearer_token() {
        let (url, mut requests) = webhook(200).await;

        send(&reqwest::Client::new(), &provider(url), &alert())
            .await
            .unwrap();

        let request = requests.recv().await.unwrap().to_lowercase();
        assert!(request.contains("authorization: bearer secret"));
        assert!(request.contains("sentry mode: front door in entrance was opened at"));
    }

    #[tokio::test]
    async fn server_errors_are_worth_retrying() {
        let (url, _requests) = webhook(503).await;

        let error = send(&reqwest::Client::new(), &provider(url), &alert())
            .await
            .unwrap_err();

        assert!(matches!(error, SendError::Retryable(_)), "{error:?}");
    }

    #[tokio::test]
    async fn a_rejected_request_is_not_retried() {
        let (url, _requests) = webhook(401).await;

        let error = send(&reqwest::Client::new(), &provider(url), &alert())
            .await
            .unwrap_err();

        assert!(matches!(error, SendError::Permanent(_)), "{error:?}");
    }

    #[tokio::test]
    async fn an_unreachable_provider_is_worth_retrying() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/hook", listener.local_addr().unwrap());
        drop(listener);

        let error = send(&reqwest::Client::new(), &provider(url), &alert())
            .await
            .unwrap_err();

        assert!(matches!(error, SendError::Retryable(_)), "{error:?}");
    }

    #[test]
    fn telegram_threads_are_addressed_when_configured() {
        let config = TelegramProviderConfig {
            bot_token: "t".to_string(),
            chat_id: "42".to_string(),
            message_thread_id: Some(7),
        };
        let payload = NotificationPayload::from_alert("telegram", &alert());

        let body = build_telegram_body(&config, &payload);

        assert_eq!(body["chat_id"], "42");
        assert_eq!(body["message_thread_id"], 7);
    }
}
