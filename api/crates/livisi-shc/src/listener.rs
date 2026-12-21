//! The SHC's realtime event socket.
//!
//! A dedicated thread keeps the websocket connected (tungstenite's blocking
//! API) and hands every message to the application over a channel; it
//! reconnects with a growing delay and a fresh token each time.

use std::thread::{self, JoinHandle};
use std::time::Duration;

use reqwest::Url;
use tokio::sync::mpsc;
use tungstenite::connect;

use crate::client::ShcClient;
use livisi_home::domain::unrecognized::Received;

/// SHC 1 ("Classic") hosts the events websocket on the same port as its REST
/// API (8080); SHC 2 uses a dedicated port (9090). See the openHAB
/// livisismarthome binding's URLCreator.createEventsURL().
const CLASSIC_EVENTS_PORT: u16 = 8080;
const EVENTS_PORT: u16 = 9090;

/// Starts the listener thread. `is_classic` is asked on every reconnect,
/// because the controller type is only known once the devices are loaded.
/// The thread ends when the receiving side of `events` is dropped.
pub fn spawn(
    client: ShcClient,
    is_classic: impl Fn() -> bool + Send + 'static,
    events: mpsc::Sender<Received>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        // The reconnect loop relies on tungstenite's blocking `connect`/`read`,
        // so we keep a small runtime around purely to drive the async token fetch.
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(err) => {
                log::error!("Could not build websocket runtime: {}", err);
                return;
            }
        };

        let reset_delay = Duration::from_secs(1);
        let max_retry_delay = Duration::from_secs(60);
        let mut retry_delay = reset_delay;

        loop {
            // Re-fetch a fresh token on every (re)connect. The token captured at
            // startup eventually expires; without refreshing it here a reconnect
            // would silently fail forever and realtime updates would stop until
            // the gateway is restarted.
            match rt.block_on(client.request_token()) {
                Ok(token) => {
                    let token_encoded =
                        urlencoding::encode(token.access_token.as_str()).into_owned();
                    if let Some(url) = build_events_url(
                        client.base_url(),
                        &token_encoded,
                        is_classic(),
                        client.events_port(),
                    ) {
                        match connect(url.as_str()) {
                            Ok((mut socket, _response)) => {
                                log::info!("Connected to Livisi websocket.");
                                retry_delay = reset_delay;
                                while let Ok(msg) = socket.read() {
                                    // Pings and the like are no events.
                                    if let Ok(payload) = msg.to_text()
                                        && msg.is_text()
                                        && events.blocking_send(read(payload)).is_err()
                                    {
                                        log::info!(
                                            "Event receiver is gone, stopping the Livisi websocket."
                                        );
                                        return;
                                    }
                                }
                                log::warn!("Livisi websocket disconnected.");
                            }
                            Err(err) => {
                                log::warn!("Livisi websocket connection failed: {}", err);
                            }
                        }
                    }
                }
                Err(err) => {
                    log::warn!("Could not get token for websocket subscription: {}", err);
                }
            }

            thread::sleep(retry_delay);
            retry_delay = std::cmp::min(retry_delay + retry_delay, max_retry_delay);
        }
    })
}

fn read(payload: &str) -> Received {
    let received = Received::read(payload);
    if received.event.is_none() {
        log::warn!("Ignoring a malformed websocket payload; see the unrecognized events.");
    }
    received
}

fn build_events_url(
    base_url: &str,
    token: &str,
    is_classic: bool,
    port_override: Option<u16>,
) -> Option<Url> {
    let ws_base = if base_url.starts_with("https://") {
        base_url.replacen("https://", "wss://", 1)
    } else {
        base_url.replacen("http://", "ws://", 1)
    };

    let mut url =
        match Url::parse(&(ws_base.trim_end_matches('/').to_string() + "/events?token=" + token)) {
            Ok(url) => url,
            Err(err) => {
                log::error!("Could not parse websocket URL from BASE_URL: {}", err);
                return None;
            }
        };

    let port = if let Some(port) = port_override {
        port
    } else if is_classic {
        CLASSIC_EVENTS_PORT
    } else {
        EVENTS_PORT
    };
    if let Err(err) = url.set_port(Some(port)) {
        log::error!("Could not set websocket port to {}: {:?}", port, err);
        return None;
    }

    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_url_uses_the_port_of_the_controller_generation() {
        let classic = build_events_url("http://10.0.0.43:8080", "tok", true, None).unwrap();
        assert_eq!(classic.as_str(), "ws://10.0.0.43:8080/events?token=tok");
        let shc2 = build_events_url("http://10.0.0.43:8080", "tok", false, None).unwrap();
        assert_eq!(shc2.as_str(), "ws://10.0.0.43:9090/events?token=tok");
    }

    #[test]
    fn an_override_beats_the_generation_port() {
        let url = build_events_url("http://10.0.0.43:8080", "tok", false, Some(1234)).unwrap();
        assert_eq!(url.as_str(), "ws://10.0.0.43:1234/events?token=tok");
    }

    #[test]
    fn https_becomes_wss() {
        let url = build_events_url("https://shc.local", "tok", false, None).unwrap();
        assert_eq!(url.scheme(), "wss");
    }

    #[test]
    fn malformed_payloads_give_no_event_but_are_reported() {
        let received = read("not json");
        assert!(received.event.is_none());
        assert_eq!(received.unrecognized.unwrap().payload, "not json");
    }
}
