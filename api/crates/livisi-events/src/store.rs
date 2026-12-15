//! SQL access to `events` and `event_deliveries`.

use std::fmt;
use std::time::Duration;

use chrono::{DateTime, Utc};
use deadpool_postgres::GenericClient;
use livisi_infrastructure::{Database, DatabaseError};
use serde::Serialize;
use tokio_postgres::Row;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum EventBusError {
    #[error("event bus database error: {0}")]
    Database(#[from] tokio_postgres::Error),
    #[error("event bus connection error: {0}")]
    Connection(#[from] DatabaseError),
    #[error("could not serialise event {event_type}: {source}")]
    Serialize {
        event_type: &'static str,
        source: serde_json::Error,
    },
    #[error("no delivery for event {seq} and handler {handler} can be retried")]
    NotRetryable { seq: i64, handler: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryStatus {
    Pending,
    Processing,
    Done,
    Failed,
    Dead,
}

impl DeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Processing => "processing",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Dead => "dead",
        }
    }
}

impl DeliveryStatus {
    pub const ALL: [DeliveryStatus; 5] = [
        Self::Pending,
        Self::Processing,
        Self::Done,
        Self::Failed,
        Self::Dead,
    ];

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}

impl fmt::Display for DeliveryStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// An event as it is written by `publish`.
pub(crate) struct NewEvent<'a> {
    pub id: Uuid,
    pub event_type: &'a str,
    pub version: i32,
    pub aggregate_id: String,
    pub payload: serde_json::Value,
    pub occurred_at: DateTime<Utc>,
    pub correlation_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub(crate) struct StoredEvent {
    pub seq: i64,
    pub id: Uuid,
    pub event_type: String,
    pub event_version: i32,
    pub aggregate_id: String,
    pub payload: serde_json::Value,
    pub occurred_at: DateTime<Utc>,
    pub correlation_id: Option<Uuid>,
}

impl From<&Row> for StoredEvent {
    fn from(row: &Row) -> Self {
        Self {
            seq: row.get("seq"),
            id: row.get("id"),
            event_type: row.get("event_type"),
            event_version: row.get("event_version"),
            aggregate_id: row.get("aggregate_id"),
            payload: row.get("payload"),
            occurred_at: row.get("occurred_at"),
            correlation_id: row.get("correlation_id"),
        }
    }
}

/// A delivery claimed for processing.
#[derive(Debug, Clone)]
pub(crate) struct Claimed {
    pub event_seq: i64,
    pub handler: String,
    pub attempts: i32,
}

/// A delivery with its event, for inspection.
#[derive(Debug, Clone, Serialize)]
pub struct DeliveryView {
    pub event_seq: i64,
    pub event_id: Uuid,
    pub event_type: String,
    pub event_version: i32,
    pub aggregate_id: String,
    pub payload: serde_json::Value,
    pub occurred_at: DateTime<Utc>,
    pub handler: String,
    pub status: String,
    pub attempts: i32,
    pub next_attempt_at: DateTime<Utc>,
    pub last_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

const SCHEMA: &str = "
create table if not exists events (
    seq bigserial primary key,
    id uuid not null unique,
    event_type text not null,
    event_version integer not null,
    aggregate_id text not null,
    payload jsonb not null,
    occurred_at timestamptz not null,
    correlation_id uuid
);

create table if not exists event_deliveries (
    event_seq bigint not null references events (seq) on delete cascade,
    handler text not null,
    status text not null,
    attempts integer not null default 0,
    next_attempt_at timestamptz not null,
    locked_until timestamptz,
    last_error text,
    updated_at timestamptz not null,
    primary key (event_seq, handler)
);

create index if not exists event_deliveries_due
    on event_deliveries (status, next_attempt_at);
";

pub(crate) async fn migrate(database: &Database) -> Result<(), EventBusError> {
    database.client().await?.batch_execute(SCHEMA).await?;
    Ok(())
}

/// Appends `event` and creates a pending delivery per handler, on `client`
/// (normally the caller's transaction).
pub(crate) async fn append(
    client: &impl GenericClient,
    event: &NewEvent<'_>,
    handlers: &[&'static str],
) -> Result<i64, EventBusError> {
    let row = client
        .query_one(
            "insert into events (id, event_type, event_version, aggregate_id, payload, occurred_at, correlation_id) \
             values ($1, $2, $3, $4, $5, $6, $7) returning seq",
            &[
                &event.id,
                &event.event_type,
                &event.version,
                &event.aggregate_id,
                &event.payload,
                &event.occurred_at,
                &event.correlation_id,
            ],
        )
        .await?;
    let seq: i64 = row.get("seq");

    if !handlers.is_empty() {
        let names: Vec<&str> = handlers.to_vec();
        client
            .execute(
                "insert into event_deliveries (event_seq, handler, status, attempts, next_attempt_at, updated_at) \
                 select $1, name, 'pending', 0, $3, $3 from unnest($2::text[]) as name",
                &[&seq, &names, &event.occurred_at],
            )
            .await?;
    }
    Ok(seq)
}

/// Leases up to `limit` due deliveries until `lease_until`.
///
/// Due means pending/failed with `next_attempt_at` reached, or processing
/// with an expired lease (the worker died). A delivery is skipped while the
/// same handler still has an earlier, unfinished delivery for the same
/// aggregate, which keeps each handler's view of an aggregate in order.
/// `dead` deliveries do not block later ones.
pub(crate) async fn claim(
    database: &Database,
    limit: i64,
    lease_until: DateTime<Utc>,
) -> Result<Vec<Claimed>, EventBusError> {
    let client = database.client().await?;
    let rows = client
        .query(
            "update event_deliveries set status = 'processing', locked_until = $2, updated_at = $1 \
             where (event_seq, handler) in ( \
                 select d.event_seq, d.handler from event_deliveries d \
                 join events e on e.seq = d.event_seq \
                 where ((d.status in ('pending', 'failed') and d.next_attempt_at <= $1) \
                        or (d.status = 'processing' and d.locked_until < $1)) \
                   and not exists ( \
                       select 1 from event_deliveries d2 join events e2 on e2.seq = d2.event_seq \
                       where d2.handler = d.handler and e2.aggregate_id = e.aggregate_id \
                         and d2.event_seq < d.event_seq and d2.status not in ('done', 'dead')) \
                 order by d.event_seq limit $3 for update of d skip locked) \
             returning event_seq, handler, attempts",
            &[&Utc::now(), &lease_until, &limit],
        )
        .await?;
    let mut claimed: Vec<Claimed> = rows
        .iter()
        .map(|row| Claimed {
            event_seq: row.get("event_seq"),
            handler: row.get("handler"),
            attempts: row.get("attempts"),
        })
        .collect();
    claimed.sort_by_key(|c| c.event_seq);
    Ok(claimed)
}

pub(crate) async fn load_event(
    database: &Database,
    seq: i64,
) -> Result<StoredEvent, EventBusError> {
    let client = database.client().await?;
    let row = client
        .query_one(
            "select seq, id, event_type, event_version, aggregate_id, payload, occurred_at, correlation_id \
             from events where seq = $1",
            &[&seq],
        )
        .await?;
    Ok(StoredEvent::from(&row))
}

pub(crate) async fn mark_done(
    database: &Database,
    seq: i64,
    handler: &str,
) -> Result<(), EventBusError> {
    let client = database.client().await?;
    client
        .execute(
            "update event_deliveries set status = 'done', attempts = attempts + 1, locked_until = null, \
             last_error = null, updated_at = $3 where event_seq = $1 and handler = $2",
            &[&seq, &handler, &Utc::now()],
        )
        .await?;
    Ok(())
}

/// Records a failed attempt; `next_attempt_at` is ignored for `dead`.
pub(crate) async fn mark_failed(
    database: &Database,
    seq: i64,
    handler: &str,
    status: DeliveryStatus,
    next_attempt_at: DateTime<Utc>,
    error: &str,
) -> Result<(), EventBusError> {
    let client = database.client().await?;
    client
        .execute(
            "update event_deliveries set status = $3, attempts = attempts + 1, next_attempt_at = $4, \
             last_error = $5, locked_until = null, updated_at = $6 where event_seq = $1 and handler = $2",
            &[
                &seq,
                &handler,
                &status.as_str(),
                &next_attempt_at,
                &error,
                &Utc::now(),
            ],
        )
        .await?;
    Ok(())
}

pub(crate) async fn deliveries(
    database: &Database,
    status: Option<DeliveryStatus>,
    limit: i64,
) -> Result<Vec<DeliveryView>, EventBusError> {
    let client = database.client().await?;
    let status = status.map(DeliveryStatus::as_str);
    let rows = client
        .query(
            "select d.event_seq, e.id as event_id, e.event_type, e.event_version, e.aggregate_id, \
             e.payload, e.occurred_at, d.handler, d.status, d.attempts, d.next_attempt_at, \
             d.last_error, d.updated_at \
             from event_deliveries d join events e on e.seq = d.event_seq \
             where ($1::text is null or d.status = $1) order by d.event_seq desc, d.handler limit $2",
            &[&status, &limit],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|row| DeliveryView {
            event_seq: row.get("event_seq"),
            event_id: row.get("event_id"),
            event_type: row.get("event_type"),
            event_version: row.get("event_version"),
            aggregate_id: row.get("aggregate_id"),
            payload: row.get("payload"),
            occurred_at: row.get("occurred_at"),
            handler: row.get("handler"),
            status: row.get("status"),
            attempts: row.get("attempts"),
            next_attempt_at: row.get("next_attempt_at"),
            last_error: row.get("last_error"),
            updated_at: row.get("updated_at"),
        })
        .collect())
}

/// Puts a failed or dead delivery back in the queue, with a fresh attempt count.
pub(crate) async fn retry(
    database: &Database,
    seq: i64,
    handler: &str,
) -> Result<(), EventBusError> {
    let client = database.client().await?;
    let updated = client
        .execute(
            "update event_deliveries set status = 'pending', attempts = 0, next_attempt_at = $3, \
             last_error = null, locked_until = null, updated_at = $3 \
             where event_seq = $1 and handler = $2 and status in ('failed', 'dead')",
            &[&seq, &handler, &Utc::now()],
        )
        .await?;
    if updated == 0 {
        return Err(EventBusError::NotRetryable {
            seq,
            handler: handler.to_owned(),
        });
    }
    Ok(())
}

/// Number of deliveries per status; statuses without any are left out.
pub(crate) async fn stats(
    database: &Database,
) -> Result<Vec<(DeliveryStatus, i64)>, EventBusError> {
    let client = database.client().await?;
    let rows = client
        .query(
            "select status, count(*) as total from event_deliveries group by status",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .filter_map(|row| {
            let status: String = row.get("status");
            DeliveryStatus::parse(&status).map(|status| (status, row.get("total")))
        })
        .collect())
}

/// Deletes completed deliveries older than `retention`. Events stay as an audit log.
pub(crate) async fn purge_done(
    database: &Database,
    retention: Duration,
) -> Result<u64, EventBusError> {
    let before =
        Utc::now() - chrono::Duration::from_std(retention).unwrap_or(chrono::Duration::days(30));
    let client = database.client().await?;
    Ok(client
        .execute(
            "delete from event_deliveries where status = 'done' and updated_at < $1",
            &[&before],
        )
        .await?)
}
