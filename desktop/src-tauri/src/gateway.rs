//! Finding the gateway the desktop app shows.

use serde::Serialize;
use std::time::Duration;
use url::Url;

/// Why no gateway could be opened. The setup page says it in the user's language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    NoAddress,
    InvalidAddress,
    Unreachable,
    NoGateway,
    NotSaved,
}

/// What the user typed as an address, as the gateway's base URL: a missing scheme becomes
/// `http://`, and of a pasted link into the web UI only the gateway remains. The gateway
/// always lives at the root of its host.
pub fn normalize_gateway_url(input: &str) -> Result<Url, Problem> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(Problem::NoAddress);
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("http://{trimmed}")
    };
    let mut url = Url::parse(&with_scheme).map_err(|_| Problem::InvalidAddress)?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(Problem::InvalidAddress);
    }
    url.set_path("/");
    url.set_query(None);
    url.set_fragment(None);
    Ok(url)
}

fn at(gateway: &Url, path: &str) -> Url {
    let mut url = gateway.clone();
    url.set_path(path);
    url
}

/// The web UI of a gateway.
pub fn ui_url(gateway: &Url) -> Url {
    at(gateway, "/ui/")
}

/// Checks that a gateway answers at the address: its public `/api/server` says how to log in.
pub async fn check_gateway(gateway: &Url) -> Result<(), Problem> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| Problem::Unreachable)?;
    let response = client
        .get(at(gateway, "/api/server"))
        .send()
        .await
        .map_err(|_| Problem::Unreachable)?;
    if !response.status().is_success() {
        return Err(Problem::NoGateway);
    }
    let config: serde_json::Value = response.json().await.map_err(|_| Problem::NoGateway)?;
    config.get("authMode").map(|_| ()).ok_or(Problem::NoGateway)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn adds_http_and_keeps_only_the_gateway() {
        for (typed, expected) in [
            ("  192.168.1.10:8000/ ", "http://192.168.1.10:8000/"),
            ("https://home.example", "https://home.example/"),
            (
                "https://home.example/ui/rooms/Bad?x=1#top",
                "https://home.example/",
            ),
        ] {
            assert_eq!(normalize_gateway_url(typed).unwrap().as_str(), expected);
        }
    }

    #[test]
    fn rejects_what_is_not_a_web_address() {
        assert_eq!(normalize_gateway_url("   "), Err(Problem::NoAddress));
        for typed in ["ftp://home.example", "http://", "javascript://x"] {
            assert_eq!(normalize_gateway_url(typed), Err(Problem::InvalidAddress));
        }
    }

    #[test]
    fn the_ui_lives_under_ui() {
        let gateway = normalize_gateway_url("home.example").unwrap();
        assert_eq!(ui_url(&gateway).as_str(), "http://home.example/ui/");
    }

    /// Answers one request with `status` and `body`; returns the address.
    async fn serve_once(status: &'static str, body: &'static str) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 1024];
            let _ = stream.read(&mut request).await;
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes()).await;
        });
        Url::parse(&format!("http://{address}")).unwrap()
    }

    #[tokio::test]
    async fn accepts_a_gateway() {
        let gateway = serve_once("200 OK", r#"{"authMode":"none","basicAuth":false}"#).await;
        assert_eq!(check_gateway(&gateway).await, Ok(()));
    }

    #[tokio::test]
    async fn rejects_other_web_servers() {
        for (status, body) in [
            ("200 OK", r#"{"hello":"world"}"#),
            ("200 OK", "<html></html>"),
            ("404 Not Found", "{}"),
        ] {
            let other = serve_once(status, body).await;
            assert_eq!(check_gateway(&other).await, Err(Problem::NoGateway));
        }
    }

    #[tokio::test]
    async fn reports_an_unreachable_gateway() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let gateway = Url::parse(&format!("http://{address}")).unwrap();
        assert_eq!(check_gateway(&gateway).await, Err(Problem::Unreachable));
    }
}
