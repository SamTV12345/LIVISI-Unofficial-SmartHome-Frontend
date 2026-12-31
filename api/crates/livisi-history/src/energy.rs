//! What the meters counted. The controller adds it up for each quarter of an hour, day, month and
//! year; the gateway keeps the sums, so that they outlive the controller's own records.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};

use crate::service::HistoryStore;

/// The sums of one meter, e.g. what it fed in on each day.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EnergySeries {
    /// The number of the meter itself, which outlives a reset of the controller.
    pub meter: String,
    pub flow: String,
    pub step: String,
}

/// How much energy it was from a time on, until the next sum begins.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergySum {
    pub at: DateTime<Utc>,
    pub kwh: f64,
    /// In euros, if there is a tariff.
    pub cost: Option<f64>,
}

#[async_trait]
pub trait EnergyStore: HistoryStore {
    /// A sum grows until its time is over. One that is smaller than the known one is from a
    /// controller that has not seen all of the time, and is not taken.
    async fn add_sums(&self, series: &EnergySeries, sums: &[EnergySum]) -> Result<(), String>;
    /// The sums from `start` up to `end` in the order of time.
    async fn sums(
        &self,
        series: &EnergySeries,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<EnergySum>, String>;
}

/// The controller's own sums.
#[async_trait]
pub trait EnergyRecords: Send + Sync {
    async fn sums(
        &self,
        series: &EnergySeries,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<EnergySum>, String>;
}

/// For each step how many days back its sums are asked for at first, and how many days are asked for
/// again later, as the last sum was not complete.
const STEPS: [(&str, i64, i64); 4] = [
    ("fifteenminutes", 30, 1),
    ("day", 3650, 3),
    ("month", 3650, 62),
    ("year", 3650, 732),
];

#[derive(Clone)]
pub struct EnergyHistory {
    store: Arc<dyn EnergyStore>,
}

impl EnergyHistory {
    pub fn new(store: Arc<dyn EnergyStore>) -> Self {
        Self { store }
    }

    /// Keeps what the controller answered, and adds what only the gateway still knows.
    pub async fn complete(
        &self,
        series: &EnergySeries,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
        answered: &[EnergySum],
    ) -> Result<Vec<EnergySum>, String> {
        self.store.add_sums(series, answered).await?;
        let kept = self.store.sums(series, start, end).await?;
        // The controller may answer with a sum that began just before `start`.
        let mut all: BTreeMap<DateTime<Utc>, EnergySum> =
            answered.iter().map(|sum| (sum.at, *sum)).collect();
        all.extend(kept.into_iter().map(|sum| (sum.at, sum)));
        Ok(all.into_values().collect())
    }

    /// Takes over the controller's sums of the meters, given as meter and flow. Returns how many
    /// sums there were.
    pub async fn catch_up(
        &self,
        records: &dyn EnergyRecords,
        meters: &[(String, String)],
        now: DateTime<Utc>,
    ) -> usize {
        let mut taken_over = 0;
        for (meter, flow) in meters {
            for (step, first_look, overlap) in STEPS {
                let series = EnergySeries {
                    meter: meter.clone(),
                    flow: flow.clone(),
                    step: step.to_owned(),
                };
                match self
                    .catch_up_with(records, &series, first_look, overlap, now)
                    .await
                {
                    Ok(count) => taken_over += count,
                    Err(error) => log::warn!(
                        "The energy of {meter} ({flow}, {step}) could not be taken over; the next refresh tries again: {error}"
                    ),
                }
            }
        }
        taken_over
    }

    async fn catch_up_with(
        &self,
        records: &dyn EnergyRecords,
        series: &EnergySeries,
        first_look: i64,
        overlap: i64,
        now: DateTime<Utc>,
    ) -> Result<usize, String> {
        let origin = format!("energy/{}/{}/{}", series.meter, series.flow, series.step);
        let start = match self.store.taken_over_until(&origin).await? {
            Some(until) => until - Duration::days(overlap),
            None => now - Duration::days(first_look),
        };
        let sums = records.sums(series, start, now).await?;
        self.store.add_sums(series, &sums).await?;
        self.store.set_taken_over_until(&origin, now).await?;
        Ok(sums.len())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::{Point, Reading, Series};

    #[derive(Default)]
    struct Memory {
        sums: Mutex<HashMap<EnergySeries, BTreeMap<DateTime<Utc>, EnergySum>>>,
        until: Mutex<HashMap<String, DateTime<Utc>>>,
    }

    #[async_trait]
    impl HistoryStore for Memory {
        async fn add(&self, _: &[Reading]) -> Result<(), String> {
            Ok(())
        }
        async fn course(
            &self,
            _: &Series,
            _: DateTime<Utc>,
            _: DateTime<Utc>,
            _: Option<Duration>,
        ) -> Result<Vec<Point>, String> {
            Ok(Vec::new())
        }
        async fn last_before(&self, _: &Series, _: DateTime<Utc>) -> Result<Option<Point>, String> {
            Ok(None)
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

    #[async_trait]
    impl EnergyStore for Memory {
        async fn add_sums(&self, series: &EnergySeries, sums: &[EnergySum]) -> Result<(), String> {
            let mut all = self.sums.lock().unwrap();
            let known = all.entry(series.clone()).or_default();
            for sum in sums {
                if known.get(&sum.at).is_none_or(|known| known.kwh <= sum.kwh) {
                    known.insert(sum.at, *sum);
                }
            }
            Ok(())
        }
        async fn sums(
            &self,
            series: &EnergySeries,
            start: DateTime<Utc>,
            end: DateTime<Utc>,
        ) -> Result<Vec<EnergySum>, String> {
            let all = self.sums.lock().unwrap();
            let known = all.get(series).into_iter();
            Ok(known
                .flat_map(|sums| sums.range(start..end).map(|(_, sum)| *sum))
                .collect())
        }
    }

    #[derive(Default)]
    struct Controller {
        asked: Mutex<Vec<(String, i64)>>,
        down: bool,
    }

    #[async_trait]
    impl EnergyRecords for Controller {
        async fn sums(
            &self,
            series: &EnergySeries,
            start: DateTime<Utc>,
            end: DateTime<Utc>,
        ) -> Result<Vec<EnergySum>, String> {
            if self.down {
                return Err("no answer".into());
            }
            let days = (end - start).num_days();
            self.asked.lock().unwrap().push((series.step.clone(), days));
            Ok(vec![sum(0, 1.0)])
        }
    }

    fn at(day: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + Duration::days(20_000 + day)
    }

    fn sum(day: i64, kwh: f64) -> EnergySum {
        EnergySum {
            at: at(day),
            kwh,
            cost: Some(kwh / 4.0),
        }
    }

    fn days() -> EnergySeries {
        EnergySeries {
            meter: "m1".into(),
            flow: "supply".into(),
            step: "day".into(),
        }
    }

    #[tokio::test]
    async fn what_the_controller_forgot_is_still_known() {
        let history = EnergyHistory::new(Arc::new(Memory::default()));
        let all = [sum(0, 4.0), sum(1, 5.0)];
        let complete = async |answered: &[EnergySum]| {
            history
                .complete(&days(), at(0), at(5), answered)
                .await
                .unwrap()
        };
        assert_eq!(complete(&all).await, all);
        // After a reset in the middle of the second day; the third one is new.
        let after = complete(&[sum(1, 2.0), sum(2, 3.0)]).await;
        assert_eq!(after, [sum(0, 4.0), sum(1, 5.0), sum(2, 3.0)]);
        // The day went on.
        assert_eq!(complete(&[sum(2, 6.0)]).await[2], sum(2, 6.0));
        assert_eq!(complete(&[]).await.len(), 3);
    }

    #[tokio::test]
    async fn the_sums_are_taken_over_for_every_step_and_later_only_the_last_ones() {
        let history = EnergyHistory::new(Arc::new(Memory::default()));
        let meters = [("m1".to_owned(), "supply".to_owned())];
        let down = Controller {
            down: true,
            ..Controller::default()
        };
        assert_eq!(history.catch_up(&down, &meters, at(1)).await, 0);

        let controller = Controller::default();
        assert_eq!(history.catch_up(&controller, &meters, at(1)).await, 4);
        history.catch_up(&controller, &meters, at(2)).await;
        let asked = controller.asked.lock().unwrap();
        let of_days: Vec<i64> = asked
            .iter()
            .filter(|(step, _)| step == "day")
            .map(|(_, days)| *days)
            .collect();
        assert_eq!(of_days, [3650, 4]);
        assert_eq!(asked[0], ("fifteenminutes".to_owned(), 30));
    }
}
