use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde_json::Value;

use crate::domain::{Point, Reading, Series, step_for};

/// Keeps the readings.
#[async_trait]
pub trait HistoryStore: Send + Sync {
    /// A second reading of a series for the same time replaces the first.
    async fn add(&self, readings: &[Reading]) -> Result<(), String>;
    /// The readings from `start` up to `end` in the order of time, or their means over each `step`.
    async fn course(
        &self,
        series: &Series,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        step: Option<Duration>,
    ) -> Result<Vec<Point>, String>;
    async fn last_before(
        &self,
        series: &Series,
        time: DateTime<Utc>,
    ) -> Result<Option<Point>, String>;
    /// Up to when the controller's records of an origin were taken over.
    async fn taken_over_until(&self, origin: &str) -> Result<Option<DateTime<Utc>>, String>;
    async fn set_taken_over_until(&self, origin: &str, time: DateTime<Utc>) -> Result<(), String>;
}

/// Something that the controller may have records of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub origin: String,
    /// The controller's name for it.
    pub entity: String,
    /// The properties it has now. The records may write them differently.
    pub properties: Vec<String>,
}

/// One value the controller recorded, as it wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub at: DateTime<Utc>,
    pub property: String,
    pub value: String,
}

pub const PAGE_SIZE: usize = 2000;
/// A million records of one capability; more than any controller has.
const MOST_PAGES: u32 = 500;

/// The controller's own records.
#[async_trait]
pub trait Records: Send + Sync {
    /// At most [`PAGE_SIZE`] records; pages count from 1.
    async fn page(
        &self,
        entity: &str,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        page: u32,
    ) -> Result<Vec<Record>, String>;
}

/// The controller writes down a change a little after it happened.
const OVERLAP: Duration = Duration::hours(1);
/// How far back the first look into the controller's records goes.
const FIRST_LOOK: Duration = Duration::days(3650);

#[derive(Clone)]
pub struct HistoryService {
    store: Arc<dyn HistoryStore>,
}

impl HistoryService {
    pub fn new(store: Arc<dyn HistoryStore>) -> Self {
        Self { store }
    }

    pub async fn record(&self, readings: &[Reading]) -> Result<(), String> {
        if readings.is_empty() {
            return Ok(());
        }
        self.store.add(readings).await
    }

    /// The course of a series. Only changes are kept, so a value holds until the next one: the
    /// course begins with what held at `start` and ends with what holds at `end`, or `now`.
    pub async fn course(
        &self,
        series: &Series,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Vec<Point>, String> {
        let end = end.min(now);
        if start >= end {
            return Ok(Vec::new());
        }
        let mut points: Vec<Point> = Vec::new();
        if let Some(before) = self.store.last_before(series, start).await? {
            points.push(Point {
                at: start,
                ..before
            });
        }
        let step = step_for(end - start);
        let within = self.store.course(series, start, end, step).await?;
        points.extend(within.into_iter().filter(|point| point.at > start));
        // The last point may be a mean; what holds is the last reading.
        if let Some(last) = self.store.last_before(series, end).await?
            && points.last().is_none_or(|point| point.at < end)
        {
            points.push(Point { at: end, ..last });
        }
        Ok(points)
    }

    /// Every single reading, beginning with what held at `start`.
    pub async fn every_reading(
        &self,
        series: &Series,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<Point>, String> {
        let before = self.store.last_before(series, start).await?;
        let mut points: Vec<Point> = before
            .map(|point| Point { at: start, ..point })
            .into_iter()
            .collect();
        points.extend(self.store.course(series, start, end, None).await?);
        Ok(points)
    }

    /// Takes over what the controller recorded and the gateway does not have: at first everything,
    /// later what happened while the gateway was not running. Returns how many records there were.
    pub async fn catch_up(
        &self,
        records: &dyn Records,
        sources: &[Source],
        now: DateTime<Utc>,
    ) -> usize {
        let mut taken_over = 0;
        let mut failures = 0;
        for source in sources {
            match self.catch_up_with(records, source, now).await {
                Ok(count) => taken_over += count,
                Err(error) => {
                    failures += 1;
                    log::debug!("No records of {} taken over: {error}", source.entity);
                }
            }
        }
        if failures > 0 {
            log::warn!(
                "The controller's records of {failures} of {} capabilities could not be taken over; the next refresh tries again.",
                sources.len()
            );
        }
        taken_over
    }

    async fn catch_up_with(
        &self,
        records: &dyn Records,
        source: &Source,
        now: DateTime<Utc>,
    ) -> Result<usize, String> {
        let start = self
            .store
            .taken_over_until(&source.origin)
            .await?
            .map_or(now - FIRST_LOOK, |until| until - OVERLAP);
        let mut taken_over = 0;
        let mut previous = Vec::new();
        for page in 1..=MOST_PAGES {
            let found = records.page(&source.entity, start, now, page).await?;
            // Not every controller counts the pages.
            if found == previous {
                break;
            }
            let readings: Vec<Reading> = found
                .iter()
                .filter_map(|record| reading_of(source, record))
                .collect();
            self.record(&readings).await?;
            taken_over += readings.len();
            if found.len() < PAGE_SIZE {
                break;
            }
            previous = found;
        }
        self.store.set_taken_over_until(&source.origin, now).await?;
        Ok(taken_over)
    }
}

fn reading_of(source: &Source, record: &Record) -> Option<Reading> {
    let property = source
        .properties
        .iter()
        .find(|known| known.eq_ignore_ascii_case(&record.property))
        .unwrap_or(&record.property);
    let value = match record.value.trim() {
        text if text.eq_ignore_ascii_case("true") => Value::Bool(true),
        text if text.eq_ignore_ascii_case("false") => Value::Bool(false),
        text => serde_json::Number::from_f64(text.parse().ok()?)?.into(),
    };
    let series = Series {
        origin: source.origin.clone(),
        property: property.clone(),
    };
    Reading::new(series, record.at, &value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Memory {
        readings: Mutex<Vec<Reading>>,
        until: Mutex<HashMap<String, DateTime<Utc>>>,
    }

    impl Memory {
        fn of(&self, series: &Series) -> Vec<Point> {
            let mut points: Vec<Point> = self
                .readings
                .lock()
                .unwrap()
                .iter()
                .filter(|reading| reading.series == *series)
                .map(|reading| Point {
                    at: reading.at,
                    value: reading.value,
                })
                .collect();
            points.sort_by_key(|point| point.at);
            points
        }
    }

    #[async_trait]
    impl HistoryStore for Memory {
        async fn add(&self, readings: &[Reading]) -> Result<(), String> {
            self.readings.lock().unwrap().extend_from_slice(readings);
            Ok(())
        }
        async fn course(
            &self,
            series: &Series,
            start: DateTime<Utc>,
            end: DateTime<Utc>,
            _step: Option<Duration>,
        ) -> Result<Vec<Point>, String> {
            let points = self.of(series).into_iter();
            Ok(points
                .filter(|point| (start..end).contains(&point.at))
                .collect())
        }
        async fn last_before(
            &self,
            series: &Series,
            time: DateTime<Utc>,
        ) -> Result<Option<Point>, String> {
            Ok(self.of(series).into_iter().rfind(|point| point.at < time))
        }
        async fn taken_over_until(&self, origin: &str) -> Result<Option<DateTime<Utc>>, String> {
            Ok(self.until.lock().unwrap().get(origin).copied())
        }
        async fn set_taken_over_until(
            &self,
            origin: &str,
            time: DateTime<Utc>,
        ) -> Result<(), String> {
            self.until.lock().unwrap().insert(origin.to_owned(), time);
            Ok(())
        }
    }

    #[derive(Default)]
    struct Controller {
        records: Vec<Record>,
        asked_from: Mutex<Vec<DateTime<Utc>>>,
        down: bool,
    }

    #[async_trait]
    impl Records for Controller {
        async fn page(
            &self,
            _entity: &str,
            start: DateTime<Utc>,
            _end: DateTime<Utc>,
            page: u32,
        ) -> Result<Vec<Record>, String> {
            if self.down {
                return Err("no answer".into());
            }
            self.asked_from.lock().unwrap().push(start);
            let skip = (page as usize - 1) * PAGE_SIZE;
            Ok(self
                .records
                .iter()
                .skip(skip)
                .take(PAGE_SIZE)
                .cloned()
                .collect())
        }
    }

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minute)
    }

    fn series(property: &str) -> Series {
        Series {
            origin: "1.RoomTemperature".into(),
            property: property.into(),
        }
    }

    fn source() -> Source {
        Source {
            origin: "1.RoomTemperature".into(),
            entity: "RWE.RST.1.RoomTemperature".into(),
            properties: vec!["temperature".into()],
        }
    }

    fn record(minute: i64, property: &str, value: &str) -> Record {
        Record {
            at: at(minute),
            property: property.into(),
            value: value.into(),
        }
    }

    #[tokio::test]
    async fn a_value_holds_until_the_next_one() {
        let service = HistoryService::new(Arc::new(Memory::default()));
        let readings: Vec<_> = [(0, 20), (90, 21)]
            .map(|(minute, value)| {
                Reading::new(series("temperature"), at(minute), &value.into()).unwrap()
            })
            .into();
        service.record(&readings).await.unwrap();
        let course = async |start, end| {
            let points = service
                .course(&series("temperature"), at(start), at(end), at(200))
                .await
                .unwrap();
            points
                .iter()
                .map(|point| ((point.at - at(0)).num_minutes(), point.value))
                .collect::<Vec<_>>()
        };
        assert_eq!(course(60, 120).await, [(60, 20.0), (90, 21.0), (120, 21.0)]);
        assert_eq!(course(10, 20).await, [(10, 20.0), (20, 20.0)]);
        // Nothing is known of the future, nor of the time before the first reading.
        assert_eq!(course(100, 900).await, [(100, 21.0), (200, 21.0)]);
        assert_eq!(course(-50, -10).await, []);
        assert_eq!(course(300, 400).await, []);
    }

    #[tokio::test]
    async fn the_controllers_records_are_taken_over_page_by_page_and_then_only_the_new_ones() {
        let store = Arc::new(Memory::default());
        let service = HistoryService::new(store.clone());
        let mut controller = Controller::default();
        for minute in 0..PAGE_SIZE as i64 + 1 {
            controller
                .records
                .push(record(minute, "Temperature", "20.5"));
        }
        let now = at(10_000);
        let count = service.catch_up(&controller, &[source()], now).await;
        assert_eq!(count, PAGE_SIZE + 1);
        assert_eq!(store.of(&series("temperature")).len(), PAGE_SIZE + 1);

        controller.records = vec![record(9_990, "Temperature", "21"), record(9_991, "x", "?")];
        let later = now + Duration::days(1);
        assert_eq!(service.catch_up(&controller, &[source()], later).await, 1);
        assert_eq!(
            *controller.asked_from.lock().unwrap(),
            [now - FIRST_LOOK, now - FIRST_LOOK, now - OVERLAP]
        );
    }

    #[tokio::test]
    async fn after_a_failure_the_same_records_are_asked_for_again() {
        let store = Arc::new(Memory::default());
        let service = HistoryService::new(store.clone());
        let down = Controller {
            down: true,
            ..Controller::default()
        };
        assert_eq!(service.catch_up(&down, &[source()], at(0)).await, 0);
        assert!(store.until.lock().unwrap().is_empty());
    }
}
