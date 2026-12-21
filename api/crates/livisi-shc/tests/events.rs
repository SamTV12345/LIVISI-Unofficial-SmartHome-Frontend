//! The event socket against the mock SHC: login per connect, parsing,
//! reconnecting, and what happens to garbage.

use std::time::Duration;

use livisi_shc::{Received, ShcClient, SocketEvent, listener};
use livisi_shc_mock::{MockShc, PASSWORD, USERNAME};
use serde_json::json;
use tokio::sync::mpsc;
use tokio::time::timeout;

fn credentials() {
    unsafe {
        std::env::set_var("USERNAME", USERNAME);
        std::env::set_var("PASSWORD", PASSWORD);
    }
}

fn event(source: &str) -> serde_json::Value {
    json!({
        "type": "StateChanged",
        "namespace": "core.RWE",
        "source": source,
        "timestamp": "2024-07-30T02:36:10.038Z",
        "properties": {"onState": true}
    })
}

async fn next(rx: &mut mpsc::Receiver<Received>) -> Received {
    timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap()
}

fn event_of(received: Received) -> SocketEvent {
    received.event.expect("an event")
}

async fn started() -> (MockShc, mpsc::Receiver<Received>) {
    credentials();
    let mock = MockShc::start().await;
    let client = ShcClient::new(mock.base_url()).with_events_port(mock.addr().port());
    let (tx, rx) = mpsc::channel(16);
    listener::spawn(client, || false, tx);
    let waited = async {
        while mock.sockets_open() == 0 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    timeout(Duration::from_secs(5), waited)
        .await
        .expect("the listener connects");
    (mock, rx)
}

#[tokio::test]
async fn events_arrive_parsed_and_the_socket_authenticates_with_a_fresh_token() {
    let (mock, mut rx) = started().await;
    mock.push_event(event("/capability/abc"));
    let got = event_of(next(&mut rx).await);
    assert_eq!(got.source, "/capability/abc");
    assert_eq!(got.r#type, "StateChanged");
    assert_eq!(mock.socket_tokens(), vec!["token-1".to_string()]);
    mock.assert_clean();
}

#[tokio::test]
async fn malformed_payloads_are_reported_without_closing_the_socket() {
    let (mock, mut rx) = started().await;
    mock.push_raw("this is not json");
    mock.push_event(event("/device/x"));
    let garbage = next(&mut rx).await;
    assert!(garbage.event.is_none());
    assert_eq!(garbage.unrecognized.unwrap().payload, "this is not json");
    let got = event_of(next(&mut rx).await);
    assert_eq!(got.source, "/device/x");
}

#[tokio::test]
async fn a_dropped_connection_is_reestablished_with_a_new_token() {
    let (mock, mut rx) = started().await;
    mock.drop_sockets();
    let waited = async {
        while mock.socket_tokens().len() < 2 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(Duration::from_secs(10), waited)
        .await
        .expect("it reconnects");
    assert_eq!(
        mock.socket_tokens(),
        vec!["token-1".to_string(), "token-2".to_string()]
    );
    // Wait until the new socket is registered before pushing.
    while mock.sockets_open() == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    mock.push_event(event("/capability/after"));
    let got = event_of(next(&mut rx).await);
    assert_eq!(got.source, "/capability/after");
    mock.assert_clean();
}

#[tokio::test]
async fn the_listener_stops_when_nobody_listens_anymore() {
    credentials();
    let mock = MockShc::start().await;
    let client = ShcClient::new(mock.base_url()).with_events_port(mock.addr().port());
    let (tx, rx) = mpsc::channel(1);
    let handle = listener::spawn(client, || false, tx);
    while mock.sockets_open() == 0 {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(rx);
    mock.push_event(event("/capability/a"));
    let finished = tokio::task::spawn_blocking(move || handle.join());
    timeout(Duration::from_secs(5), finished)
        .await
        .expect("the thread ends")
        .unwrap()
        .unwrap();
}
