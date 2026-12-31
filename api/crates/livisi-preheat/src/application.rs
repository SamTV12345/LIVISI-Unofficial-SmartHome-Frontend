use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use futures::lock::Mutex;
use serde::{Deserialize, Serialize};

use crate::domain::{Room, start_now};

/// The rooms with a heating.
#[async_trait]
pub trait House: Send + Sync {
    async fn rooms(&self) -> Vec<Room>;
    /// How long the room took for one degree so far; `None` while that is not known.
    async fn minutes_per_degree(&self, location: &str) -> Result<Option<f64>, String>;
    /// Sets the target of the room.
    async fn heat(&self, location: &str, celsius: f64) -> Result<(), String>;
}

/// An early start of the heating.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Started {
    pub at: DateTime<Utc>,
    /// When the plan wants the room to be warm.
    pub planned: DateTime<Utc>,
    pub celsius: f64,
}

/// What outlives a restart.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The rooms that are heated early.
    pub rooms: BTreeSet<String>,
    /// The last early start of each room, so that nobody who turns the heating down again is
    /// overruled.
    pub started: BTreeMap<String, Started>,
}

#[async_trait]
pub trait PreheatStore: Send + Sync {
    async fn load(&self) -> Result<Kept, String>;
    async fn save(&self, kept: &Kept) -> Result<(), String>;
}

/// A month of history does not say anything else an hour later.
const RATE_AGE: Duration = Duration::hours(6);

struct Inner {
    kept: Kept,
    rates: HashMap<String, (DateTime<Utc>, Option<f64>)>,
}

pub struct PreheatService {
    house: Arc<dyn House>,
    store: Arc<dyn PreheatStore>,
    inner: Mutex<Inner>,
}

impl PreheatService {
    pub async fn new(house: Arc<dyn House>, store: Arc<dyn PreheatStore>) -> Result<Self, String> {
        let kept = store.load().await?;
        Ok(Self {
            house,
            store,
            inner: Mutex::new(Inner {
                kept,
                rates: HashMap::new(),
            }),
        })
    }

    pub async fn current(&self) -> Kept {
        self.inner.lock().await.kept.clone()
    }

    pub async fn switch(&self, location: &str, on: bool) -> Result<(), String> {
        let mut inner = self.inner.lock().await;
        let mut kept = inner.kept.clone();
        if on {
            kept.rooms.insert(location.to_owned());
        } else {
            kept.rooms.remove(location);
        }
        self.store.save(&kept).await?;
        inner.kept = kept;
        inner.rates.remove(location);
        Ok(())
    }

    /// Begins to heat where it is time. Meant to be called every minute.
    pub async fn check(&self, now: DateTime<Utc>) {
        let mut inner = self.inner.lock().await;
        if inner.kept.rooms.is_empty() {
            return;
        }
        for room in self.house.rooms().await {
            if !inner.kept.rooms.contains(&room.location) {
                continue;
            }
            let Some(rate) = self.rate(&mut inner, &room.location, now).await else {
                continue;
            };
            let Some((planned, celsius)) = start_now(&room, rate, now) else {
                continue;
            };
            let known = inner.kept.started.get(&room.location);
            if known.is_some_and(|started| started.planned == planned) {
                continue;
            }
            if let Err(error) = self.house.heat(&room.location, celsius).await {
                log::warn!("Could not begin to heat early, trying again: {error}");
                continue;
            }
            let started = Started {
                at: now,
                planned,
                celsius,
            };
            inner.kept.started.insert(room.location.clone(), started);
            if let Err(error) = self.store.save(&inner.kept).await {
                log::error!("{error}");
            }
        }
    }

    async fn rate(&self, inner: &mut Inner, location: &str, now: DateTime<Utc>) -> Option<f64> {
        if let Some((at, rate)) = inner.rates.get(location)
            && now - *at < RATE_AGE
        {
            return *rate;
        }
        match self.house.minutes_per_degree(location).await {
            Ok(rate) => {
                inner.rates.insert(location.to_owned(), (now, rate));
                rate
            }
            Err(error) => {
                log::error!("{error}");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PlanPoint;
    use std::sync::Mutex as StdMutex;

    struct Bath {
        target: StdMutex<f64>,
        rate: Option<f64>,
        down: StdMutex<bool>,
        heated: StdMutex<Vec<f64>>,
    }

    impl Bath {
        fn new(rate: Option<f64>) -> Arc<Self> {
            Arc::new(Self {
                target: StdMutex::new(17.0),
                rate,
                down: StdMutex::new(false),
                heated: StdMutex::default(),
            })
        }
    }

    #[async_trait]
    impl House for Bath {
        async fn rooms(&self) -> Vec<Room> {
            vec![Room {
                location: "bath".into(),
                temperature: 17.0,
                target: *self.target.lock().unwrap(),
                plan: vec![PlanPoint {
                    days: 127,
                    minute: 6 * 60,
                    celsius: 21.0,
                }],
                hindered: false,
            }]
        }
        async fn minutes_per_degree(&self, _: &str) -> Result<Option<f64>, String> {
            Ok(self.rate)
        }
        async fn heat(&self, _: &str, celsius: f64) -> Result<(), String> {
            if *self.down.lock().unwrap() {
                return Err("no answer".into());
            }
            *self.target.lock().unwrap() = celsius;
            self.heated.lock().unwrap().push(celsius);
            Ok(())
        }
    }

    #[derive(Default)]
    struct Memory(StdMutex<Kept>);

    #[async_trait]
    impl PreheatStore for Memory {
        async fn load(&self) -> Result<Kept, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        async fn save(&self, kept: &Kept) -> Result<(), String> {
            *self.0.lock().unwrap() = kept.clone();
            Ok(())
        }
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[tokio::test]
    async fn it_begins_once_and_does_not_overrule_who_turns_it_down() {
        let (bath, store) = (Bath::new(Some(20.0)), Arc::new(Memory::default()));
        let service = PreheatService::new(bath.clone(), store.clone())
            .await
            .unwrap();
        let time = at("2027-01-01T04:00:00Z");
        service.check(time).await;
        assert!(bath.heated.lock().unwrap().is_empty(), "nobody asked");

        service.switch("bath", true).await.unwrap();
        *bath.down.lock().unwrap() = true;
        service.check(time).await;
        *bath.down.lock().unwrap() = false;
        service.check(time + Duration::minutes(1)).await;
        assert_eq!(*bath.heated.lock().unwrap(), [21.0]);
        let started = service.current().await.started["bath"];
        assert_eq!(started.planned, at("2027-01-01T05:00:00Z"));

        *bath.target.lock().unwrap() = 17.0;
        let again = PreheatService::new(bath.clone(), store).await.unwrap();
        again.check(time + Duration::minutes(2)).await;
        assert_eq!(bath.heated.lock().unwrap().len(), 1);
        again.check(time + Duration::days(1)).await;
        assert_eq!(bath.heated.lock().unwrap().len(), 2);

        again.switch("bath", false).await.unwrap();
        *bath.target.lock().unwrap() = 17.0;
        again.check(time + Duration::days(2)).await;
        assert_eq!(bath.heated.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn without_enough_examples_the_plan_is_left_alone() {
        let bath = Bath::new(None);
        let service = PreheatService::new(bath.clone(), Arc::new(Memory::default()))
            .await
            .unwrap();
        service.switch("bath", true).await.unwrap();
        service.check(at("2027-01-01T04:59:00Z")).await;
        assert!(bath.heated.lock().unwrap().is_empty());
    }
}
