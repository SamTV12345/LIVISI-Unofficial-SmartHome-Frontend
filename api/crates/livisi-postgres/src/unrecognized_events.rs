use std::time::SystemTime;

use livisi_infrastructure::Database;

/// Of each kind this many are kept. Without it a chatty device would push out the rare events,
/// which are the interesting ones.
const KEPT_PER_KIND: i64 = 20;

/// An event of the controller the gateway has no type for.
#[derive(Debug, Clone)]
pub struct UnrecognizedEventRow {
    pub reason: String,
    pub event_type: Option<String>,
    pub source: Option<String>,
    pub kind: String,
    pub payload: String,
}

#[derive(Debug)]
pub struct StoredUnrecognizedEvent {
    pub id: i64,
    pub received_at: SystemTime,
    pub event: UnrecognizedEventRow,
}

/// Keeps the newest unrecognized events of each kind in Postgres.
#[derive(Clone)]
pub struct PostgresUnrecognizedEvents {
    database: Database,
}

impl PostgresUnrecognizedEvents {
    pub async fn new(database: Database) -> Result<Self, String> {
        database
            .client()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?
            .batch_execute(
                "
                create table if not exists unrecognized_events (
                    id bigserial primary key,
                    received_at timestamptz not null default now(),
                    reason text not null,
                    event_type text,
                    source text,
                    kind text not null,
                    payload text not null
                );
                create index if not exists unrecognized_events_kind
                    on unrecognized_events (kind, id desc);
                ",
            )
            .await
            .map_err(|err| format!("Could not create unrecognized_events table: {}", err))?;
        Ok(Self { database })
    }

    pub async fn add(&self, event: &UnrecognizedEventRow) -> Result<(), String> {
        let failed =
            |err: &dyn std::fmt::Display| format!("Could not store an unrecognized event: {}", err);
        // Postgres cannot store NUL in a text.
        let clean = |text: &str| text.replace('\0', "\u{fffd}");
        let mut client = self.database.client().await.map_err(|err| failed(&err))?;
        let kind = clean(&event.kind);
        // Insert and trim in one transaction, so a reader of /events/unrecognized
        // never catches the moment between the insert and the trim (when a chatty
        // device would briefly show one over the kept-per-kind limit).
        let transaction = client.transaction().await.map_err(|err| failed(&err))?;
        transaction
            .execute(
                "insert into unrecognized_events (reason, event_type, source, kind, payload)
                 values ($1, $2, $3, $4, $5)",
                &[
                    &event.reason,
                    &event.event_type.as_deref().map(clean),
                    &event.source.as_deref().map(clean),
                    &kind,
                    &clean(&event.payload),
                ],
            )
            .await
            .map_err(|err| failed(&err))?;
        transaction
            .execute(
                "delete from unrecognized_events
                 where kind = $1 and id <= (
                     select id from unrecognized_events
                     where kind = $1 order by id desc offset $2 limit 1
                 )",
                &[&kind, &KEPT_PER_KIND],
            )
            .await
            .map_err(|err| failed(&err))?;
        transaction.commit().await.map_err(|err| failed(&err))?;
        Ok(())
    }

    /// The newest first.
    pub async fn latest(&self, limit: i64) -> Result<Vec<StoredUnrecognizedEvent>, String> {
        let rows = self
            .database
            .client()
            .await
            .map_err(|err| format!("Could not load the unrecognized events: {}", err))?
            .query(
                "select id, received_at, reason, event_type, source, kind, payload
                 from unrecognized_events order by id desc limit $1",
                &[&limit],
            )
            .await
            .map_err(|err| format!("Could not load the unrecognized events: {}", err))?;
        Ok(rows
            .into_iter()
            .map(|row| StoredUnrecognizedEvent {
                id: row.get("id"),
                received_at: row.get("received_at"),
                event: UnrecognizedEventRow {
                    reason: row.get("reason"),
                    event_type: row.get("event_type"),
                    source: row.get("source"),
                    kind: row.get("kind"),
                    payload: row.get("payload"),
                },
            })
            .collect())
    }
}
