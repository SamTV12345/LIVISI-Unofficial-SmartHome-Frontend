use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use chrono::Utc;
use deadpool_postgres::GenericClient;
use futures::FutureExt;
use futures::future::BoxFuture;
use livisi_infrastructure::Database;
use tokio::sync::Notify;
use uuid::Uuid;

use crate::event::{Event, EventMeta, HandlerError};
use crate::store::{self, DeliveryStatus, DeliveryView, EventBusError, NewEvent, StoredEvent};

/// Tuning knobs of the processor.
#[derive(Debug, Clone)]
pub struct EventBusConfig {
    /// Fallback poll when no publish wakes the processor (e.g. a retry
    /// becoming due, or a publish from another process).
    pub poll_interval: Duration,
    /// Deliveries claimed per round.
    pub batch_size: i64,
    /// Deliveries processed at the same time.
    pub concurrency: usize,
    /// A handler running longer counts as failed.
    pub handler_timeout: Duration,
    /// Attempts before a delivery is `dead`.
    pub max_attempts: i32,
    /// Wait before retry n (the last value repeats).
    pub backoff: Vec<Duration>,
    /// Completed deliveries older than this are deleted.
    pub retention: Duration,
}

impl Default for EventBusConfig {
    fn default() -> Self {
        Self {
            poll_interval: Duration::from_secs(5),
            batch_size: 32,
            concurrency: 4,
            handler_timeout: Duration::from_secs(60),
            max_attempts: 5,
            backoff: [5, 30, 120, 600]
                .into_iter()
                .map(Duration::from_secs)
                .collect(),
            retention: Duration::from_secs(30 * 24 * 3600),
        }
    }
}

impl EventBusConfig {
    pub(crate) fn backoff_for(&self, attempt: i32) -> Duration {
        let index = usize::try_from(attempt.max(1) - 1).unwrap_or(0);
        self.backoff
            .get(index)
            .or_else(|| self.backoff.last())
            .copied()
            .unwrap_or(Duration::from_secs(60))
    }

    /// How long a claimed delivery stays leased: long enough for a slow
    /// handler, short enough that a crashed one is retried soon.
    pub(crate) fn lease(&self) -> Duration {
        self.handler_timeout + Duration::from_secs(60)
    }
}

pub(crate) type HandlerFn =
    Arc<dyn Fn(StoredEvent, i32) -> BoxFuture<'static, Result<(), HandlerError>> + Send + Sync>;

pub struct EventBus {
    pub(crate) database: Database,
    pub(crate) config: EventBusConfig,
    /// event type → (handler name, handler)
    handlers: RwLock<HashMap<&'static str, Vec<(&'static str, HandlerFn)>>>,
    pub(crate) wake: Notify,
}

impl EventBus {
    pub fn new(database: Database, config: EventBusConfig) -> Arc<Self> {
        Arc::new(Self {
            database,
            config,
            handlers: RwLock::new(HashMap::new()),
            wake: Notify::new(),
        })
    }

    /// Creates the `events` and `event_deliveries` tables when missing.
    pub async fn migrate(&self) -> Result<(), EventBusError> {
        store::migrate(&self.database).await
    }

    /// Registers `handler` under the stable name `name` for events of type `E`.
    ///
    /// Register every handler before the first publish of that type: a
    /// delivery is only created for handlers known at publish time. The name
    /// is stored with each delivery, so keep it stable across releases.
    ///
    /// # Panics
    /// When `name` is already registered for `E`, which is a wiring bug.
    pub fn subscribe<E, F, Fut>(&self, name: &'static str, handler: F)
    where
        E: Event,
        F: Fn(E, EventMeta) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        let erased: HandlerFn = Arc::new(move |stored: StoredEvent, attempt: i32| {
            match decode::<E>(&stored, attempt) {
                Ok((event, meta)) => handler(event, meta).boxed(),
                Err(error) => futures::future::ready(Err(error)).boxed(),
            }
        });
        let mut handlers = self
            .handlers
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let registered = handlers.entry(E::TYPE).or_default();
        assert!(
            registered.iter().all(|(existing, _)| *existing != name),
            "handler {name} is subscribed to {} twice",
            E::TYPE
        );
        registered.push((name, erased));
    }

    pub(crate) fn handler(&self, event_type: &str, name: &str) -> Option<HandlerFn> {
        self.handlers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(event_type)?
            .iter()
            .find(|(registered, _)| *registered == name)
            .map(|(_, handler)| handler.clone())
    }

    fn handler_names(&self, event_type: &str) -> Vec<&'static str> {
        self.handlers
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(event_type)
            .map(|handlers| handlers.iter().map(|(name, _)| *name).collect())
            .unwrap_or_default()
    }

    /// Runs `work` in one database transaction. Events published through
    /// [`Tx::publish`] are stored only if the transaction commits (an `Err`
    /// rolls everything back), and the processor is woken right after the
    /// commit.
    ///
    /// ```ignore
    /// bus.transaction(move |tx| Box::pin(async move {
    ///     tx.client().execute("update …", &[]).await?;
    ///     tx.publish(&SomethingHappened { … }).await?;
    ///     Ok(())
    /// })).await?;
    /// ```
    pub async fn transaction<T, E, F>(&self, work: F) -> Result<T, E>
    where
        E: From<EventBusError>,
        F: for<'t, 'a> FnOnce(&'t mut Tx<'a>) -> BoxFuture<'t, Result<T, E>>,
    {
        let mut client = self
            .database
            .client()
            .await
            .map_err(|e| E::from(EventBusError::Connection(e)))?;
        let transaction = client
            .transaction()
            .await
            .map_err(|e| E::from(EventBusError::Database(e)))?;
        let mut tx = Tx {
            transaction,
            bus: self,
            published: false,
        };
        let value = work(&mut tx).await?;
        let Tx {
            transaction,
            published,
            ..
        } = tx;
        transaction
            .commit()
            .await
            .map_err(|e| E::from(EventBusError::Database(e)))?;
        if published {
            self.wake.notify_one();
        }
        Ok(value)
    }

    /// Publishes a single event in its own transaction.
    pub async fn publish<E: Event>(&self, event: &E) -> Result<(), EventBusError> {
        let mut client = self.database.client().await?;
        let transaction = client.transaction().await?;
        self.append_event(&transaction, event, None).await?;
        transaction.commit().await?;
        self.wake.notify_one();
        Ok(())
    }

    async fn append_event<E: Event>(
        &self,
        client: &impl GenericClient,
        event: &E,
        correlation_id: Option<Uuid>,
    ) -> Result<(), EventBusError> {
        let payload = serde_json::to_value(event).map_err(|source| EventBusError::Serialize {
            event_type: E::TYPE,
            source,
        })?;
        let new_event = NewEvent {
            id: Uuid::now_v7(),
            event_type: E::TYPE,
            version: E::VERSION,
            aggregate_id: event.aggregate_id(),
            payload,
            occurred_at: Utc::now(),
            correlation_id,
        };
        store::append(client, &new_event, &self.handler_names(E::TYPE)).await?;
        Ok(())
    }

    /// Deliveries for inspection, newest first.
    pub async fn deliveries(
        &self,
        status: Option<DeliveryStatus>,
        limit: i64,
    ) -> Result<Vec<DeliveryView>, EventBusError> {
        store::deliveries(&self.database, status, limit).await
    }

    /// How many deliveries there are per status.
    pub async fn stats(&self) -> Result<Vec<(DeliveryStatus, i64)>, EventBusError> {
        store::stats(&self.database).await
    }

    /// Re-queues a failed or dead delivery and wakes the processor.
    pub async fn retry(&self, event_seq: i64, handler: &str) -> Result<(), EventBusError> {
        store::retry(&self.database, event_seq, handler).await?;
        self.wake.notify_one();
        Ok(())
    }
}

/// A running transaction of [`EventBus::transaction`].
pub struct Tx<'a> {
    transaction: deadpool_postgres::Transaction<'a>,
    bus: &'a EventBus,
    published: bool,
}

impl Tx<'_> {
    /// The transaction, for statements that take part in it.
    pub fn client(&self) -> &impl GenericClient {
        &self.transaction
    }

    pub async fn publish<E: Event>(&mut self, event: &E) -> Result<(), EventBusError> {
        self.publish_correlated(event, None).await
    }

    /// Publishes `event` as a consequence of another event (`correlation_id`
    /// = the id that started the chain), so the chain can be traced.
    pub async fn publish_correlated<E: Event>(
        &mut self,
        event: &E,
        correlation_id: Option<Uuid>,
    ) -> Result<(), EventBusError> {
        self.bus
            .append_event(&self.transaction, event, correlation_id)
            .await?;
        self.published = true;
        Ok(())
    }
}

/// Turns a stored row into a typed event; a failure here is permanent.
fn decode<E: Event>(stored: &StoredEvent, attempt: i32) -> Result<(E, EventMeta), HandlerError> {
    let current =
        E::upcast(stored.event_version, stored.payload.clone()).map_err(HandlerError::permanent)?;
    let event = serde_json::from_value(current).map_err(|e| {
        HandlerError::permanent(format!(
            "payload does not match {} v{}: {e}",
            E::TYPE,
            E::VERSION
        ))
    })?;
    let meta = EventMeta {
        id: stored.id,
        seq: stored.seq,
        aggregate_id: stored.aggregate_id.clone(),
        occurred_at: stored.occurred_at,
        correlation_id: stored.correlation_id,
        attempt,
    };
    Ok((event, meta))
}
