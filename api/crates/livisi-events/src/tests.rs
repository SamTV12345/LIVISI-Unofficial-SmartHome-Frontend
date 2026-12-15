//! The bus against a real Postgres.
//!
//! Point `LIVISI_TEST_DATABASE_URL` at a throw-away server; without it the
//! tests use the Postgres sidecar of the CI (`127.0.0.1:55002`). Each test
//! works in its own schema, so they can run side by side.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

use livisi_infrastructure::Database;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::{DeliveryStatus, Event, EventBus, EventBusConfig, EventBusError, HandlerError};

const DEFAULT_TEST_DATABASE_URL: &str = "postgres://postgres:postgres@127.0.0.1:55002/postgres";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Ping {
    aggregate: String,
    n: i32,
}

impl Event for Ping {
    const TYPE: &'static str = "test.ping";

    fn aggregate_id(&self) -> String {
        self.aggregate.clone()
    }
}

fn ping(aggregate: &str, n: i32) -> Ping {
    Ping {
        aggregate: aggregate.to_string(),
        n,
    }
}

fn fast_config() -> EventBusConfig {
    EventBusConfig {
        poll_interval: Duration::from_millis(50),
        backoff: vec![Duration::from_millis(50)],
        max_attempts: 3,
        handler_timeout: Duration::from_secs(5),
        ..EventBusConfig::default()
    }
}

async fn test_bus(config: EventBusConfig) -> Arc<EventBus> {
    let url = std::env::var("LIVISI_TEST_DATABASE_URL")
        .unwrap_or_else(|_| DEFAULT_TEST_DATABASE_URL.to_string());
    let schema = format!("t_{}", Uuid::now_v7().simple());

    let admin = Database::connect(&url).expect("test database url");
    admin
        .client()
        .await
        .unwrap_or_else(|e| panic!("test database at {url} is not reachable: {e}"))
        .batch_execute(&format!("create schema {schema}"))
        .await
        .expect("create test schema");

    let mut pg: tokio_postgres::Config = url.parse().unwrap();
    pg.options(format!("-c search_path={schema}"));
    let bus = EventBus::new(Database::from_config(pg).unwrap(), config);
    bus.migrate().await.expect("migrate");
    bus
}

async fn eventually<F, Fut>(what: &str, mut check: F)
where
    F: FnMut() -> Fut,
    Fut: Future<Output = bool>,
{
    for _ in 0..200 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("timed out waiting for: {what}");
}

async fn count(bus: &EventBus, status: DeliveryStatus) -> usize {
    bus.deliveries(Some(status), 100).await.unwrap().len()
}

#[tokio::test]
async fn every_handler_gets_its_own_delivery() {
    let bus = test_bus(fast_config()).await;
    let seen_a = Arc::new(Mutex::new(Vec::new()));
    let seen_b = Arc::new(Mutex::new(Vec::new()));
    for (name, seen) in [("test.a", seen_a.clone()), ("test.b", seen_b.clone())] {
        bus.subscribe::<Ping, _, _>(name, move |event, _| {
            let seen = seen.clone();
            async move {
                seen.lock().await.push(event.n);
                Ok(())
            }
        });
    }
    let processor = bus.spawn_processor();

    bus.publish(&ping("door", 1)).await.unwrap();

    eventually("both handlers done", || async {
        count(&bus, DeliveryStatus::Done).await == 2
    })
    .await;
    assert_eq!(*seen_a.lock().await, vec![1]);
    assert_eq!(*seen_b.lock().await, vec![1]);
    processor.stop(Duration::from_secs(1)).await;
}

#[tokio::test]
async fn a_failing_handler_is_retried_without_affecting_the_others() {
    let bus = test_bus(fast_config()).await;
    let attempts = Arc::new(AtomicI32::new(0));
    let healthy = Arc::new(AtomicI32::new(0));
    {
        let attempts = attempts.clone();
        bus.subscribe::<Ping, _, _>("test.flaky", move |_, meta| {
            let attempts = attempts.clone();
            async move {
                attempts.fetch_add(1, Ordering::SeqCst);
                if meta.attempt < 3 {
                    return Err(HandlerError::retry("not yet"));
                }
                Ok(())
            }
        });
    }
    {
        let healthy = healthy.clone();
        bus.subscribe::<Ping, _, _>("test.healthy", move |_, _| {
            let healthy = healthy.clone();
            async move {
                healthy.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        });
    }
    let processor = bus.spawn_processor();

    bus.publish(&ping("door", 1)).await.unwrap();

    eventually("flaky handler succeeds on attempt 3", || async {
        count(&bus, DeliveryStatus::Done).await == 2
    })
    .await;
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
    assert_eq!(
        healthy.load(Ordering::SeqCst),
        1,
        "healthy handler ran once"
    );
    processor.stop(Duration::from_secs(1)).await;
}

#[tokio::test]
async fn a_handler_that_keeps_failing_ends_up_dead_and_can_be_retried() {
    let bus = test_bus(fast_config()).await;
    let fixed = Arc::new(AtomicI32::new(0));
    {
        let fixed = fixed.clone();
        bus.subscribe::<Ping, _, _>("test.broken", move |_, _| {
            let fixed = fixed.clone();
            async move {
                if fixed.load(Ordering::SeqCst) == 0 {
                    Err(HandlerError::retry("still broken"))
                } else {
                    Ok(())
                }
            }
        });
    }
    let processor = bus.spawn_processor();

    bus.publish(&ping("door", 1)).await.unwrap();
    eventually("delivery is dead", || async {
        count(&bus, DeliveryStatus::Dead).await == 1
    })
    .await;

    let dead = bus
        .deliveries(Some(DeliveryStatus::Dead), 10)
        .await
        .unwrap();
    assert_eq!(dead[0].attempts, 3);
    assert_eq!(dead[0].last_error.as_deref(), Some("still broken"));
    assert_eq!(bus.stats().await.unwrap(), vec![(DeliveryStatus::Dead, 1)]);

    fixed.store(1, Ordering::SeqCst);
    bus.retry(dead[0].event_seq, "test.broken").await.unwrap();
    eventually("retried delivery is done", || async {
        count(&bus, DeliveryStatus::Done).await == 1
    })
    .await;
    processor.stop(Duration::from_secs(1)).await;
}

#[tokio::test]
async fn a_permanent_error_skips_the_retries() {
    let bus = test_bus(fast_config()).await;
    bus.subscribe::<Ping, _, _>("test.hopeless", |_, _| async {
        Err(HandlerError::permanent("bad request"))
    });
    let processor = bus.spawn_processor();

    bus.publish(&ping("door", 1)).await.unwrap();

    eventually("delivery is dead", || async {
        count(&bus, DeliveryStatus::Dead).await == 1
    })
    .await;
    let dead = bus
        .deliveries(Some(DeliveryStatus::Dead), 10)
        .await
        .unwrap();
    assert_eq!(dead[0].attempts, 1);
    processor.stop(Duration::from_secs(1)).await;
}

#[tokio::test]
async fn events_of_one_aggregate_are_handled_in_order() {
    let bus = test_bus(fast_config()).await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    {
        let seen = seen.clone();
        bus.subscribe::<Ping, _, _>("test.ordered", move |event, meta| {
            let seen = seen.clone();
            async move {
                // the first event fails once; the later ones must wait for it
                if event.n == 1 && meta.attempt == 1 {
                    return Err(HandlerError::retry("first try fails"));
                }
                seen.lock().await.push(event.n);
                Ok(())
            }
        });
    }
    // publish before the processor runs, so all three are due at once
    for n in 1..=3 {
        bus.publish(&ping("door", n)).await.unwrap();
    }
    let processor = bus.spawn_processor();

    eventually("all three handled", || async {
        seen.lock().await.len() == 3
    })
    .await;
    assert_eq!(*seen.lock().await, vec![1, 2, 3]);
    processor.stop(Duration::from_secs(1)).await;
}

#[tokio::test]
async fn a_rolled_back_transaction_publishes_nothing() {
    let bus = test_bus(fast_config()).await;
    bus.subscribe::<Ping, _, _>("test.any", |_, _| async { Ok(()) });

    let result: Result<(), EventBusError> = bus
        .transaction(|tx| {
            Box::pin(async move {
                tx.publish(&ping("door", 1)).await?;
                Err(EventBusError::NotRetryable {
                    seq: 0,
                    handler: "abort".to_string(),
                })
            })
        })
        .await;
    assert!(result.is_err());
    assert!(bus.deliveries(None, 10).await.unwrap().is_empty());

    bus.transaction::<_, EventBusError, _>(|tx| {
        Box::pin(async move { tx.publish(&ping("door", 2)).await })
    })
    .await
    .unwrap();
    assert_eq!(bus.deliveries(None, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_payload_of_an_unknown_version_goes_dead() {
    #[derive(Serialize, Deserialize)]
    struct Evolved {
        id: String,
    }
    impl Event for Evolved {
        const TYPE: &'static str = "test.evolved";
        const VERSION: i32 = 2;
        fn aggregate_id(&self) -> String {
            self.id.clone()
        }
    }

    let bus = test_bus(fast_config()).await;
    bus.subscribe::<Evolved, _, _>("test.evolved_reader", |_, _| async { Ok(()) });
    // an event stored by an older release, with no upcast to version 2
    bus.database
        .client()
        .await
        .unwrap()
        .batch_execute(
            "insert into events (id, event_type, event_version, aggregate_id, payload, occurred_at) \
             values (gen_random_uuid(), 'test.evolved', 1, 'x', '{}', now()); \
             insert into event_deliveries (event_seq, handler, status, next_attempt_at, updated_at) \
             select seq, 'test.evolved_reader', 'pending', now(), now() from events;",
        )
        .await
        .unwrap();
    let processor = bus.spawn_processor();

    eventually("delivery is dead", || async {
        count(&bus, DeliveryStatus::Dead).await == 1
    })
    .await;
    processor.stop(Duration::from_secs(1)).await;
}

#[test]
fn a_status_is_parsed_from_its_name() {
    for status in DeliveryStatus::ALL {
        assert_eq!(DeliveryStatus::parse(status.as_str()), Some(status));
    }
    assert_eq!(DeliveryStatus::parse("lost"), None);
}
