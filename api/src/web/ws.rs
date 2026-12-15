//! The websocket the UI listens on: every event of the SHC is passed on to
//! all connected clients as it arrives.

use axum::extract::State;
use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use livisi_home::domain::socket_event::SocketEvent;
use serde_json::json;
use tokio::sync::broadcast;

use crate::application::AppState;

/// Fan-out of live events to the UI's websocket sessions. Cloning is cheap;
/// every clone feeds the same sessions.
#[derive(Clone)]
pub struct LiveFeed {
    sender: broadcast::Sender<String>,
}

impl LiveFeed {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(512);
        Self { sender }
    }

    /// Passes `event` on to every connected client (none connected is fine).
    pub fn send(&self, event: &SocketEvent) {
        let payload = json!({ "message": event }).to_string();
        let _ = self.sender.send(payload);
    }

    fn subscribe(&self) -> broadcast::Receiver<String> {
        self.sender.subscribe()
    }
}

impl Default for LiveFeed {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) async fn start_connection(
    State(state): State<AppState>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    let receiver = state.live.subscribe();
    ws.on_upgrade(move |socket| websocket_session(socket, receiver))
}

async fn websocket_session(mut socket: WebSocket, mut receiver: broadcast::Receiver<String>) {
    loop {
        tokio::select! {
            broadcast_item = receiver.recv() => {
                match broadcast_item {
                    Ok(payload) => {
                        if socket.send(WsMessage::Text(payload.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        continue;
                    }
                    Err(_) => {
                        break;
                    }
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(WsMessage::Ping(payload))) => {
                        if socket.send(WsMessage::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(WsMessage::Close(_))) | None => {
                        break;
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) => {
                        break;
                    }
                }
            }
        }
    }
}
