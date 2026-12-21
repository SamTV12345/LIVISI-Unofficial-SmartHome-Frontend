//! The parts wired together the way `Application::build` does it, against
//! a real Postgres (`LIVISI_TEST_DATABASE_URL`).

use std::sync::Arc;
use std::time::Duration;

use livisi_events::{EventBus, EventBusConfig};
use livisi_home::application::{Controller, HomeEvents, HomeService, HomeState};
use livisi_home::domain::capability::CapabilityStateResponse;
use livisi_home::domain::device::DeviceResponse;
use livisi_home::domain::unrecognized::Received;
use livisi_infrastructure::Database;
use livisi_notifiers::HttpNotifier;
use livisi_postgres::{PostgresSettingsRepository, PostgresSnapshotRepository};
use livisi_sentry::application::SentryService;
use livisi_sentry::domain::{NotificationProviderConfig, SentrySettings, WebhookProviderConfig};
use livisi_shc::{ShcClient, ShcController};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::event_bus::BusHomeEvents;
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

fn home_with_front_door() -> HomeService {
    // Nothing here talks to a controller; the port is only needed to be built.
    let controller: Arc<dyn Controller> = Arc::new(ShcController::new(ShcClient::new(
        "http://127.0.0.1:1".to_string(),
    )));
    let home = HomeService::new(controller, HomeState::new());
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
    home.state().write(|data| {
        data.set_devices(devices);
        data.set_capabilities_state(states);
    });
    home
}

#[tokio::test]
async fn alerts_reach_the_webhook_even_after_a_failed_attempt() {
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
    let sentry = Arc::new(
        SentryService::new(
            Arc::new(PostgresSettingsRepository::new(database).await.unwrap()),
            Arc::new(HttpNotifier::new().unwrap()),
        )
        .await
        .unwrap(),
    );
    sentry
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
    crate::event_bus::subscribe_sentry(&bus, sentry);
    let processor = bus.spawn_processor();

    let home = home_with_front_door();
    let live = LiveFeed::new();
    let (events_tx, events_rx) = mpsc::channel(8);
    let published: Arc<dyn HomeEvents> = Arc::new(BusHomeEvents::new(bus.clone()));
    crate::ingest::spawn(
        events_rx,
        home.clone(),
        published,
        live,
        crate::exposure::ChangeBus::new(),
        mpsc::unbounded_channel().0,
        mpsc::channel(1).0,
    );

    let event = Received::read(
        &json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/device/device-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": { "isBatteryLow": true }
        })
        .to_string(),
    );
    events_tx.send(event).await.unwrap();

    let request = tokio::time::timeout(Duration::from_secs(10), webhook.recv())
        .await
        .expect("the alert never arrived")
        .unwrap();
    assert!(
        request.contains("Batterie schwach: Front Door"),
        "{request}"
    );

    bus.publish(&crate::event_bus::BridgeStopped(
        livisi_sentry::domain::BridgeStopped {
            bridge: "Matter".to_string(),
            occurred_at: "2026-12-20T10:00:03Z".to_string(),
        },
    ))
    .await
    .unwrap();
    let request = tokio::time::timeout(Duration::from_secs(10), webhook.recv())
        .await
        .expect("the outage was never reported")
        .unwrap();
    assert!(request.contains("Bridge aus: Matter"), "{request}");

    processor.stop(Duration::from_secs(2)).await;
}

#[tokio::test]
async fn a_refresh_is_snapshotted_and_can_be_restored() {
    use crate::application::HomeConfig;
    use livisi_home::domain::{ConfigRefreshed, HomeEvent};
    use livisi_snapshots::Snapshots;

    let database = database_in_fresh_schema().await;
    let bus = EventBus::new(
        database.clone(),
        EventBusConfig {
            poll_interval: Duration::from_millis(50),
            ..EventBusConfig::default()
        },
    );
    bus.migrate().await.unwrap();

    let home = home_with_front_door();
    let snapshots = Snapshots::new(
        Arc::new(PostgresSnapshotRepository::new(database).await.unwrap()),
        Arc::new(HomeConfig(home.state().clone())),
    );
    crate::event_bus::subscribe_snapshots(&bus, snapshots.clone());
    let processor = bus.spawn_processor();

    BusHomeEvents::new(bus.clone())
        .publish(&HomeEvent::ConfigRefreshed(ConfigRefreshed {
            device_count: 1,
        }))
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
    home.state().write(|data| data.devices.clear());
    snapshots.restore_latest().await.unwrap();
    assert_eq!(home.read(|data| data.devices.len()), 1);

    processor.stop(Duration::from_secs(2)).await;
}

#[tokio::test]
async fn the_richest_snapshot_is_the_one_with_most_devices_even_when_it_is_not_the_latest() {
    use livisi_snapshots::SnapshotRepository;

    let repository = PostgresSnapshotRepository::new(database_in_fresh_schema().await)
        .await
        .unwrap();
    assert_eq!(repository.load_richest().await.unwrap(), None);

    let full = json!({"devices": {"a": {}, "b": {}, "c": {}}});
    repository
        .save(&json!({"devices": {"a": {}}}))
        .await
        .unwrap();
    repository.save(&full).await.unwrap();
    // A controller being rebuilt saves smaller ones afterwards.
    repository
        .save(&json!({"devices": {"a": {}, "b": {}}}))
        .await
        .unwrap();
    repository.save(&json!({"locations": []})).await.unwrap();

    assert_eq!(repository.load_richest().await.unwrap(), Some(full));
    assert_eq!(
        repository.load_latest().await.unwrap(),
        Some(json!({"locations": []}))
    );
}

#[tokio::test]
async fn an_event_of_the_shc_reaches_whoever_listens_for_exposed_devices() {
    use livisi_exposure::application::StateChanges;
    use livisi_exposure::domain::{Ability, StateChange};

    let home = home_with_front_door();
    let (events_tx, events_rx) = mpsc::channel(8);
    let published: Arc<dyn HomeEvents> = Arc::new(NoEvents);
    let changes = crate::exposure::ChangeBus::new();
    let mut stream = changes.subscribe();
    crate::ingest::spawn(
        events_rx,
        home,
        published,
        LiveFeed::new(),
        changes,
        mpsc::unbounded_channel().0,
        mpsc::channel(1).0,
    );

    let event = Received::read(
        &json!({
            "type": "StateChanged",
            "namespace": "core.RWE",
            "desc": "/desc",
            "source": "/capability/cap-1",
            "timestamp": "2024-01-02T00:00:00Z",
            "properties": { "isOpen": true }
        })
        .to_string(),
    );
    events_tx.send(event).await.unwrap();

    let change = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("no change arrived")
        .unwrap();
    let StateChange::Changed(device) = change else {
        panic!("unexpected {change:?}");
    };
    assert_eq!(device.name, "Front Door");
    assert_eq!(device.abilities, vec![Ability::Contact { open: true }]);
}

/// Publishes nowhere; these tests do not look at the durable bus.
struct NoEvents;

#[async_trait::async_trait]
impl HomeEvents for NoEvents {
    async fn publish(&self, _event: &livisi_home::domain::HomeEvent) -> Result<(), String> {
        Ok(())
    }
}
