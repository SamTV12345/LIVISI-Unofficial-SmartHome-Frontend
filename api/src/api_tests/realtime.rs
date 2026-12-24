use super::*;

fn device_event(id: &str, properties: Value) -> Value {
    json!({
        "type": "StateChanged",
        "namespace": "core.RWE",
        "desc": "/desc/device/WDS.RWE/1.0/event/StateChanged",
        "source": format!("/device/{id}"),
        "timestamp": "2026-12-15T10:00:00.000Z",
        "properties": properties,
    })
}

const DEVICE: &str = "3ab75667305a4db88fa62c3944fda20a";

fn connect(
    base: &str,
) -> tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>> {
    let url = format!("{}/websocket", base.replacen("http://", "ws://", 1));
    let (socket, _) = tungstenite::connect(url).expect("the websocket opens");
    socket
}

async fn wait_for_socket(gateway: &Gateway) {
    for _ in 0..100 {
        if gateway.mock.sockets_open() > 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the gateway never connected to the SHC's event socket");
}

#[tokio::test]
async fn the_gateway_listens_to_the_shc_events_after_start() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    // Same login as for the REST calls would be reused, but the socket asks for its own token.
    assert_eq!(gateway.mock.socket_tokens().len(), 1);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_device_event_changes_the_registry() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isReachable": false})));
    let devices = gateway
        .eventually("/device", |d| {
            d[DEVICE]["state"]["isReachable"]["value"] == json!(false)
        })
        .await;
    assert_eq!(
        devices[DEVICE]["state"]["isReachable"]["value"],
        json!(false)
    );
}

#[tokio::test]
async fn events_reach_the_ui_over_the_websocket() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    let base = gateway.base.clone();
    let reader = tokio::task::spawn_blocking(move || {
        let mut socket = connect(&base);
        socket.read().expect("an event arrives")
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isReachable": true})));
    let message = tokio::time::timeout(Duration::from_secs(10), reader)
        .await
        .expect("in time")
        .unwrap();
    let payload: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
    assert_eq!(payload["message"]["source"], format!("/device/{DEVICE}"));
}

#[tokio::test]
async fn every_connected_client_gets_every_event() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let base = gateway.base.clone();
            tokio::task::spawn_blocking(move || {
                connect(&base)
                    .read()
                    .unwrap()
                    .to_text()
                    .unwrap()
                    .to_string()
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(500)).await;
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isReachable": true})));
    for reader in readers {
        let text = tokio::time::timeout(Duration::from_secs(10), reader)
            .await
            .unwrap()
            .unwrap();
        assert!(text.contains(DEVICE));
    }
}

#[tokio::test]
async fn a_websocket_client_that_pings_gets_a_pong() {
    let gateway = Gateway::start().await;
    let base = gateway.base.clone();
    let pong = tokio::task::spawn_blocking(move || {
        let mut socket = connect(&base);
        socket
            .send(tungstenite::Message::Ping(vec![1, 2, 3].into()))
            .unwrap();
        socket.read().unwrap()
    })
    .await
    .unwrap();
    assert_eq!(pong, tungstenite::Message::Pong(vec![1, 2, 3].into()));
}

#[tokio::test]
async fn the_gateway_reconnects_to_the_shc_after_it_dropped_the_socket() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    gateway.mock.drop_sockets();
    for _ in 0..200 {
        if gateway.mock.socket_tokens().len() >= 2 && gateway.mock.sockets_open() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(gateway.mock.socket_tokens().len() >= 2, "no reconnect");
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isReachable": false})));
    gateway
        .eventually("/device", |d| {
            d[DEVICE]["state"]["isReachable"]["value"] == json!(false)
        })
        .await;
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_low_battery_event_is_announced_on_the_event_bus() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isBatteryLow": true})));
    let deliveries = gateway
        .eventually("/events/deliveries?limit=50", |d| {
            d.as_array()
                .is_some_and(|a| a.iter().any(|e| e["eventType"] == "registry.battery_low"))
        })
        .await;
    assert!(
        deliveries
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["handler"].as_str().is_some())
    );
}

#[tokio::test]
async fn a_file_start_does_not_listen_to_the_shc() {
    let exported = {
        let source = Gateway::start().await;
        let path = std::env::temp_dir().join(format!("registry-{}.json", Uuid::now_v7()));
        std::fs::write(&path, assert_ok(source.get("/api/all").await).to_string()).unwrap();
        path
    };
    let gateway = Gateway::start_with(Options {
        args: Args {
            file: Some(exported.to_string_lossy().into_owned()),
            restore: false,
        },
        ..Options::default()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(gateway.mock.sockets_open(), 0);
    let _ = std::fs::remove_file(exported);
}

#[tokio::test]
async fn events_without_a_type_can_be_looked_at_and_the_rare_ones_stay() {
    let gateway = Gateway::start().await;
    wait_for_socket(&gateway).await;
    assert_eq!(
        assert_ok(gateway.get("/events/unrecognized").await),
        json!([])
    );

    // A rare one, then nonsense, then a chatty device, and one we know.
    let rare = device_event(DEVICE, json!({"tilted": true}));
    gateway.mock.push_event(rare.clone());
    gateway.mock.push_raw("not json");
    for count in 0..25 {
        gateway
            .mock
            .push_event(device_event(DEVICE, json!({"tiltCount": count})));
    }
    gateway
        .mock
        .push_event(device_event(DEVICE, json!({"isReachable": false})));

    let newest = json!({"tiltCount": 24});
    // Wait for the settled state: the newest stored and the chatty device
    // trimmed to its limit. Polling must not stop on a transient count while
    // the store is still trimming, or the length assert below flakes.
    let events = gateway
        .eventually("/events/unrecognized", |events| {
            events[0]["payload"]["properties"] == newest
                && events.as_array().is_some_and(|all| all.len() == 22)
        })
        .await;
    let events = events.as_array().unwrap();
    assert_eq!(
        events.len(),
        22,
        "20 of the chatty device, the nonsense, the rare one"
    );

    assert_eq!(events[20]["reason"], "malformed");
    assert_eq!(events[20]["payload"], "not json");
    assert_eq!(events[20]["eventType"], Value::Null);
    assert_eq!(events[21]["reason"], "unknown_properties");
    assert_eq!(events[21]["eventType"], "StateChanged");
    assert_eq!(events[21]["source"], format!("/device/{DEVICE}"));
    assert_eq!(events[21]["payload"], rare);
}
