//! The contexts wired together the way `Application::build` does it, against
//! a real Postgres (`LIVISI_TEST_DATABASE_URL`).

use std::sync::Arc;
use std::time::Duration;

use livisi_alerting::{
    AlertingService, NotificationProviderConfig, SentrySettings, WebhookProviderConfig,
};
use livisi_events::{EventBus, EventBusConfig};
use livisi_infrastructure::Database;
use livisi_registry::Registry;
use livisi_shc::SocketEvent;
use livisi_shc::api_lib::capability::CapabilityStateResponse;
use livisi_shc::api_lib::device::DeviceResponse;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::web::ws::LiveFeed;

const DEFAULT_TEST_DATABASE_URL: &str = "postgres://postgres:postgres@127.0.0.1:55002/postgres";

async fn database_in_fresh_schema() -> Database {
    let url = std::env::var("LIVISI_TEST_DATABASE_URL")
        .unwrap_or_else(|_| DEFAULT_TEST_DATABASE_URL.to_string());
    let schema = format!("w_{}", Uuid::now_v7().simple());

    let admin = Database::connect(&url).expect("test database url");
    admin
        .client()
        .await
        .unwrap_or_else(|e| panic!("test database at {url} is not reachable: {e}"))
        .batch_execute(&format!("create schema {schema}"))
        .await
        .expect("create test schema");

    let mut config: tokio_postgres::Config = url.parse().unwrap();
    config.options(format!("-c search_path={schema}"));
    Database::from_config(config).unwrap()
}

/// A webhook that fails the first request with a 503 and accepts the rest;
/// returns its url and the bodies it received.
async fn flaky_webhook() -> (String, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut requests = 0;
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let mut buffer = vec![0u8; 8192];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            requests += 1;
            let status = if requests == 1 { 503 } else { 200 };
            if status == 200 {
                let _ = tx.send(String::from_utf8_lossy(&buffer[..read]).into_owned());
            }
            let reply =
                format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            let _ = stream.write_all(reply.as_bytes()).await;
        }
    });
    (url, rx)
}

fn registry_with_front_door() -> Registry {
    let registry = Registry::new();
    let devices: DeviceResponse = serde_json::from_value(json!([{
        "manufacturer": "RWE",
        "type": "WDS",
        "version": "1.0",
        "product": "SHC.RWE",
        "serialNumber": "serial-1",
        "id": "device-1",
        "location": "/location/loc-1",
        "capabilities": ["/capability/cap-1"],
        "config": { "name": "Front Door" }
    }]))
    .unwrap();
    let states: CapabilityStateResponse = serde_json::from_value(json!([{
        "id": "cap-1",
        "state": { "isOpen": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" } }
    }]))
    .unwrap();
    registry.write(|data| {
        data.set_devices(devices);
        data.set_capabilities_state(states);
    });
    registry
}

#[tokio::test]
async fn a_low_battery_reaches_the_webhook_even_after_a_failed_attempt() {
    let database = database_in_fresh_schema().await;
    let bus = EventBus::new(
        database.clone(),
        EventBusConfig {
            poll_interval: Duration::from_millis(50),
            backoff: vec![Duration::from_millis(100)],
            ..EventBusConfig::default()
        },
    );
    bus.migrate().await.unwrap();

    let (url, mut webhook) = flaky_webhook().await;
    let alerting = Arc::new(AlertingService::new(database).await.unwrap());
    alerting
        .update_settings(SentrySettings {
            enabled: true,
            monitored_device_ids: vec![],
            provider: NotificationProviderConfig::Webhook(WebhookProviderConfig {
                url,
                bearer_token: "secret".to_string(),
            }),
        })
        .await
        .unwrap();
    livisi_alerting::subscribe(&bus, alerting);
    let processor = bus.spawn_processor();

    let registry = registry_with_front_door();
    let live = LiveFeed::new();
    let (events_tx, events_rx) = mpsc::channel(8);
    crate::ingest::spawn(events_rx, registry.clone(), bus.clone(), live);

    let event: SocketEvent = serde_json::from_value(json!({
        "type": "StateChanged",
        "namespace": "core.RWE",
        "desc": "/desc",
        "source": "/device/device-1",
        "timestamp": "2024-01-02T00:00:00Z",
        "properties": { "isBatteryLow": true }
    }))
    .unwrap();
    events_tx.send(event).await.unwrap();

    let request = tokio::time::timeout(Duration::from_secs(10), webhook.recv())
        .await
        .expect("the alert never arrived")
        .unwrap();
    assert!(
        request.contains("Batterie schwach: Front Door"),
        "{request}"
    );

    processor.stop(Duration::from_secs(2)).await;
}

#[tokio::test]
async fn a_refresh_is_snapshotted_and_can_be_restored() {
    use crate::application::RegistryConfig;
    use livisi_registry::ConfigRefreshed;
    use livisi_snapshots::{SnapshotRepository, Snapshots};

    let database = database_in_fresh_schema().await;
    let bus = EventBus::new(
        database.clone(),
        EventBusConfig {
            poll_interval: Duration::from_millis(50),
            ..EventBusConfig::default()
        },
    );
    bus.migrate().await.unwrap();

    let registry = registry_with_front_door();
    let snapshots = Snapshots::new(
        SnapshotRepository::new(database).await.unwrap(),
        Arc::new(RegistryConfig(registry.clone())),
    );
    livisi_snapshots::subscribe(&bus, snapshots.clone());
    let processor = bus.spawn_processor();

    bus.publish(&ConfigRefreshed { device_count: 1 })
        .await
        .unwrap();

    // Wait for the handler, then lose the registry's content and restore it.
    let mut restored = false;
    for _ in 0..100 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        if snapshots.restore_latest().await.is_ok() {
            restored = true;
            break;
        }
    }
    assert!(restored, "no snapshot was written");
    registry.write(|data| data.devices.clear());
    snapshots.restore_latest().await.unwrap();
    assert_eq!(registry.read(|data| data.devices.len()), 1);

    processor.stop(Duration::from_secs(2)).await;
}
