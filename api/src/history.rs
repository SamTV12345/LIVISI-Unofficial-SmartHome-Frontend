//! Feeds the history: with every change the controller reports, with the states it has at a
//! refresh, and with its own records of the time when the gateway was not listening.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDateTime, Utc};
use livisi_events::{EventBus, HandlerError};
use livisi_history::{
    HistoryService, PAGE_SIZE, Reading, Record, Records, Series, Source, readings_in,
};
use livisi_home::application::HomeService;
use livisi_home::domain::Home;
use livisi_home::domain::socket_event::SocketEvent;
use serde_json::{Map, Value};
use tokio::sync::mpsc;

use crate::event_bus::HeardConfigRefreshed;
use crate::ingest::plain_values;

pub const TAKE_OVER_ON_CONFIG_REFRESHED: &str = "history.take_over_on_config_refreshed";
/// How many readings wait while the database does not answer.
const WAITING: usize = 10_000;
const BATCH: usize = 500;
const RETRY: Duration = Duration::from_secs(5);

/// Takes the readings of the controller's events, away from the path of the others.
#[derive(Clone)]
pub struct Recorder(mpsc::Sender<Reading>);

impl Recorder {
    pub fn spawn(history: HistoryService) -> Self {
        let (sender, mut readings) = mpsc::channel(WAITING);
        tokio::spawn(async move {
            let mut batch = Vec::with_capacity(BATCH);
            while readings.recv_many(&mut batch, BATCH).await > 0 {
                while let Err(error) = history.record(&batch).await {
                    log::error!(
                        "Could not keep {} readings, trying again: {error}",
                        batch.len()
                    );
                    tokio::time::sleep(RETRY).await;
                }
                batch.clear();
            }
        });
        Self(sender)
    }

    #[cfg(test)]
    pub fn deaf() -> Self {
        Self(mpsc::channel(1).0)
    }

    /// Keeps what an event says about the values of a capability.
    pub fn hear(&self, home: &HomeService, event: &SocketEvent) {
        if event.is_occurrence() {
            return;
        }
        let Some(capability) = event.source.strip_prefix("/capability/") else {
            return;
        };
        let Some(origin) = home.read(|home| origin_of(home, capability)) else {
            return;
        };
        let properties = plain_values(serde_json::to_value(&event.properties).unwrap_or_default());
        let at = time(&event.timestamp).unwrap_or_else(Utc::now);
        for reading in readings_in(&origin, at, &properties) {
            // Rather lose one than hold up the home.
            let _ = self.0.try_send(reading);
        }
    }
}

/// The controller means UTC, also where it does not say so.
fn time(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .map(|time| time.to_utc())
        .or_else(|_| text.parse::<NaiveDateTime>().map(|time| time.and_utc()))
        .ok()
}

/// Where a capability measures. A controller that was reset gives its devices new ids, but the
/// serial number and the kind of capability stay. A device can have several of a kind; then only
/// the id tells them apart.
fn origin_of(home: &Home, capability: &str) -> Option<String> {
    let known = home.capabilities.iter().find(|c| c.id == capability)?;
    let of_the_kind = home
        .capabilities
        .iter()
        .filter(|c| c.device == known.device && c.r#type == known.r#type)
        .count();
    let device = home
        .devices
        .get(known.device.trim_start_matches("/device/"))?;
    Some(if of_the_kind == 1 && !device.serial_number.is_empty() {
        format!("{}.{}", device.serial_number, known.r#type)
    } else {
        capability.to_owned()
    })
}

pub fn series_of(home: &HomeService, capability: &str, property: &str) -> Option<Series> {
    Some(Series {
        origin: home.read(|home| origin_of(home, capability))?,
        property: property.to_owned(),
    })
}

/// Everything that has values, and the values it has now.
fn states(home: &Home) -> (Vec<Source>, Vec<Reading>) {
    let mut sources = Vec::new();
    let mut readings = Vec::new();
    for device in home.devices.values() {
        for state in device.capability_state.iter().flat_map(|states| &states.0) {
            let Some(origin) = origin_of(home, &state.id) else {
                continue;
            };
            let Some(kind) = home.capabilities.iter().find(|c| c.id == state.id) else {
                continue;
            };
            // By way of text, as an f32 of 21.2 is 21.200000762939453 in a `Value`.
            let values: Map<String, Value> = serde_json::to_string(&state.state)
                .ok()
                .and_then(|text| serde_json::from_str(&text).ok())
                .unwrap_or_default();
            sources.push(Source {
                origin: origin.clone(),
                entity: format!(
                    "{}.{}.{}.{}",
                    device.manufacturer, device.r#type, device.serial_number, kind.r#type
                ),
                properties: values.keys().cloned().collect(),
            });
            for (property, entry) in values {
                // With 1970 the controller says that it does not know since when.
                let changed = entry["lastChanged"]
                    .as_str()
                    .and_then(time)
                    .map(|at| if at.timestamp() == 0 { Utc::now() } else { at });
                let series = Series {
                    origin: origin.clone(),
                    property,
                };
                readings.extend(changed.and_then(|at| Reading::new(series, at, &entry["value"])));
            }
        }
    }
    (sources, readings)
}

/// The controller's records, page by page.
struct ControllerRecords(HomeService);

#[async_trait]
impl Records for ControllerRecords {
    async fn page(
        &self,
        entity: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        page: u32,
    ) -> Result<Vec<Record>, String> {
        let time_text = |time: DateTime<Utc>| {
            urlencoding::encode(&time.format("%Y-%m-%dT%H:%M:%SZ").to_string()).into_owned()
        };
        let address = format!(
            "/data/capability?entityId={}&start={}&end={}&page={page}&pagesize={PAGE_SIZE}&eventType=StateChanged",
            urlencoding::encode(entity),
            time_text(start),
            time_text(end)
        );
        let rows = self
            .0
            .historic_data(&address)
            .await
            .map_err(|error| error.to_string())?;
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                Some(Record {
                    at: time(&row.event_time)?,
                    property: row.data_name,
                    value: row.data_value,
                })
            })
            .collect())
    }
}

/// After every refresh of the home, thus also at the start, the history takes over what it missed.
/// `records` is off where nobody but the gateway itself could have any.
pub fn subscribe(bus: &EventBus, history: HistoryService, home: HomeService, records: bool) {
    let busy = Arc::new(tokio::sync::Mutex::new(()));
    bus.subscribe::<HeardConfigRefreshed, _, _>(TAKE_OVER_ON_CONFIG_REFRESHED, move |_, _| {
        let (history, home, busy) = (history.clone(), home.clone(), busy.clone());
        async move {
            let (sources, readings) = home.read(states);
            history
                .record(&readings)
                .await
                .map_err(HandlerError::retry)?;
            if records {
                // The first time that are years of records, for which no other handler should wait.
                tokio::spawn(async move {
                    let Ok(_only) = busy.try_lock() else {
                        return;
                    };
                    let count = history
                        .catch_up(&ControllerRecords(home), &sources, Utc::now())
                        .await;
                    log::info!("Took {count} of the controller's records over into the history.");
                });
            }
            Ok(())
        }
    });
}
