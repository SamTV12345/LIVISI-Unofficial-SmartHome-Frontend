//! Notices when a bridge to another ecosystem is off although it has devices to offer, and says so
//! on the event bus. Restarts of a bridge, after a changed selection for example, take seconds.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use livisi_events::EventBus;
use livisi_exposure::application::ExposureService;
use livisi_exposure::domain::Protocol;
use livisi_sentry::domain as sentry;

use crate::event_bus::BridgeStopped;

const CHECK: Duration = Duration::from_secs(30);
const PATIENCE: chrono::Duration = chrono::Duration::minutes(5);

/// Watches one bridge. `name` is what a person calls it.
pub fn spawn(
    exposure: Arc<ExposureService>,
    bus: Arc<EventBus>,
    protocol: Protocol,
    name: &'static str,
) {
    tokio::spawn(async move {
        let mut outage = Outage::default();
        loop {
            tokio::time::sleep(CHECK).await;
            // Without an answer nothing is known, neither good nor bad.
            let Ok(down) = exposure.is_down(&protocol).await else {
                continue;
            };
            let Some(since) = outage.observe(down, Utc::now()) else {
                continue;
            };
            log::error!("{name} is off since {since} although devices are selected for it.");
            let event = BridgeStopped(sentry::BridgeStopped {
                bridge: name.to_owned(),
                occurred_at: since.to_rfc3339(),
            });
            match bus.publish(&event).await {
                Ok(_) => outage.reported = true,
                Err(error) => log::error!("Could not report that {name} is off: {error}"),
            }
        }
    });
}

#[derive(Default)]
struct Outage {
    since: Option<DateTime<Utc>>,
    reported: bool,
}

impl Outage {
    /// Since when the bridge is off, if that is long enough to be reported and was not yet.
    fn observe(&mut self, down: bool, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        if !down {
            *self = Self::default();
            return None;
        }
        let since = *self.since.get_or_insert(now);
        (!self.reported && now - since >= PATIENCE).then_some(since)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + chrono::Duration::minutes(minute)
    }

    #[test]
    fn an_outage_is_reported_once_and_only_when_it_lasts() {
        let mut outage = Outage::default();
        assert_eq!(outage.observe(true, at(0)), None);
        assert_eq!(outage.observe(true, at(4)), None);
        assert_eq!(outage.observe(true, at(5)), Some(at(0)));
        // Not said yet: publishing failed.
        assert_eq!(outage.observe(true, at(6)), Some(at(0)));
        outage.reported = true;
        assert_eq!(outage.observe(true, at(60)), None);
    }

    #[test]
    fn a_restart_starts_the_wait_anew() {
        let mut outage = Outage::default();
        assert_eq!(outage.observe(true, at(0)), None);
        assert_eq!(outage.observe(false, at(4)), None);
        assert_eq!(outage.observe(true, at(5)), None);
        assert_eq!(outage.observe(true, at(9)), None);
        assert_eq!(outage.observe(true, at(10)), Some(at(5)));
    }
}
