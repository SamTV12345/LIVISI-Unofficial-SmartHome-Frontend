use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// A restart of the controller takes a few minutes.
const CONTROLLER_PATIENCE: Duration = Duration::minutes(10);
/// Radio has its bad moments, and the controller tries again for a while itself.
const DEVICE_PATIENCE: Duration = Duration::hours(2);
/// A cold room with a floor heating needs its time.
const HEATING_PATIENCE: Duration = Duration::hours(3);
/// So much colder than it should be a room has to be, in °C.
const COLD: f32 = 1.5;
/// A room that got warmer by this is being heated.
const WARMER: f32 = 0.3;

/// What to watch, and how to say it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub controller: bool,
    pub devices: bool,
    pub heating: bool,
    pub push: bool,
    pub sms: bool,
    /// The way that is set up for sentry mode, whether or not that is armed.
    pub sentry: bool,
}

impl Default for Settings {
    /// An SMS costs money, so it has to be asked for.
    fn default() -> Self {
        Self {
            controller: true,
            devices: true,
            heating: true,
            push: true,
            sms: false,
            sentry: true,
        }
    }
}

impl Settings {
    fn watches(&self, kind: Kind) -> bool {
        match kind {
            Kind::Controller => self.controller,
            Kind::Device => self.devices,
            Kind::Heating => self.heating,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The controller does not answer.
    Controller,
    /// The controller does not reach a device.
    Device,
    /// A room should be warmer and does not get so.
    Heating,
}

impl Kind {
    fn patience(self) -> Duration {
        match self {
            Self::Controller => CONTROLLER_PATIENCE,
            Self::Device => DEVICE_PATIENCE,
            // The wait is over when the trouble is noticed.
            Self::Heating => Duration::zero(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trouble {
    pub kind: Kind,
    /// Empty for the controller.
    pub device: String,
    pub name: String,
    pub room: Option<String>,
    pub since: DateTime<Utc>,
    /// Whether it lasted long enough to be told.
    pub told: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub room: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Climate {
    pub device: Device,
    pub current: f32,
    pub target: f32,
    /// A window is open, so the heating is turned down.
    pub paused: bool,
}

/// How the home is now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observation {
    pub unreachable: Vec<Device>,
    pub climates: Vec<Climate>,
}

/// A room that should get warmer.
#[derive(Debug, Clone)]
struct Demand {
    since: DateTime<Utc>,
    current: f32,
    target: f32,
}

/// What is worth telling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct News {
    pub began: Vec<Trouble>,
    pub over: Vec<Trouble>,
}

impl News {
    pub fn is_empty(&self) -> bool {
        self.began.is_empty() && self.over.is_empty()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Watch {
    pub open: Vec<Trouble>,
    demands: HashMap<String, Demand>,
}

impl Watch {
    pub fn new(open: Vec<Trouble>) -> Self {
        Self {
            open,
            demands: HashMap::new(),
        }
    }

    /// Takes in how the home is; `None` when the controller did not answer.
    pub fn observe(
        &mut self,
        seen: Option<&Observation>,
        settings: &Settings,
        now: DateTime<Utc>,
    ) -> News {
        self.open.retain(|trouble| settings.watches(trouble.kind));
        let mut news = News::default();
        match seen {
            None => {
                let controller = Device {
                    id: String::new(),
                    name: "Zentrale".to_owned(),
                    room: None,
                };
                // What the devices do is not known now, so nothing changes about them.
                if settings.controller {
                    self.note(Kind::Controller, &[controller], now);
                }
            }
            Some(home) => {
                self.over(Kind::Controller, &[], &mut news);
                if settings.devices {
                    self.over(Kind::Device, &home.unreachable, &mut news);
                    self.note(Kind::Device, &home.unreachable, now);
                }
                let cold = self.cold_rooms(&home.climates, now);
                if settings.heating {
                    self.over(Kind::Heating, &cold, &mut news);
                    self.note(Kind::Heating, &cold, now);
                }
            }
        }
        for trouble in &mut self.open {
            if !trouble.told && now - trouble.since >= trouble.kind.patience() {
                trouble.told = true;
                news.began.push(trouble.clone());
            }
        }
        news
    }

    fn note(&mut self, kind: Kind, devices: &[Device], now: DateTime<Utc>) {
        for device in devices {
            let known = |trouble: &Trouble| trouble.kind == kind && trouble.device == device.id;
            if !self.open.iter().any(known) {
                self.open.push(Trouble {
                    kind,
                    device: device.id.clone(),
                    name: device.name.clone(),
                    room: device.room.clone(),
                    since: now,
                    told: false,
                });
            }
        }
    }

    /// Ends every trouble of a kind but those of the devices that still have it.
    fn over(&mut self, kind: Kind, still: &[Device], news: &mut News) {
        let ended = self.open.extract_if(.., |trouble| {
            trouble.kind == kind && !still.iter().any(|device| device.id == trouble.device)
        });
        news.over.extend(ended.filter(|trouble| trouble.told));
    }

    /// The rooms that should have become warmer long ago.
    fn cold_rooms(&mut self, climates: &[Climate], now: DateTime<Utc>) -> Vec<Device> {
        self.demands
            .retain(|id, _| climates.iter().any(|climate| climate.device.id == *id));
        let mut cold = Vec::new();
        for climate in climates {
            let id = &climate.device.id;
            if climate.paused || climate.target - climate.current < COLD {
                self.demands.remove(id);
                continue;
            }
            let fresh = Demand {
                since: now,
                current: climate.current,
                target: climate.target,
            };
            let demand = self.demands.entry(id.clone()).or_insert_with(|| {
                // After a restart nobody knows for how long the room waits, but the trouble does.
                let known = |t: &Trouble| t.kind == Kind::Heating && t.device == *id;
                Demand {
                    since: if self.open.iter().any(known) {
                        now - HEATING_PATIENCE
                    } else {
                        now
                    },
                    ..fresh.clone()
                }
            });
            if climate.target > demand.target || climate.current >= demand.current + WARMER {
                *demand = fresh;
            }
            if now - demand.since >= HEATING_PATIENCE {
                cold.push(climate.device.clone());
            }
        }
        cold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: i64) -> DateTime<Utc> {
        DateTime::UNIX_EPOCH + Duration::minutes(minute)
    }

    fn device(id: &str) -> Device {
        Device {
            id: id.into(),
            name: id.to_uppercase(),
            room: Some("Bad".into()),
        }
    }

    fn unreachable(ids: &[&str]) -> Observation {
        Observation {
            unreachable: ids.iter().map(|id| device(id)).collect(),
            ..Observation::default()
        }
    }

    fn room(current: f32, target: f32, paused: bool) -> Observation {
        Observation {
            climates: vec![Climate {
                device: device("climate"),
                current,
                target,
                paused,
            }],
            ..Observation::default()
        }
    }

    fn names(troubles: &[Trouble]) -> Vec<&str> {
        troubles.iter().map(|t| t.device.as_str()).collect()
    }

    #[test]
    fn a_silent_controller_is_told_once_and_so_is_its_return() {
        let (mut watch, settings) = (Watch::default(), Settings::default());
        assert!(watch.observe(None, &settings, at(0)).is_empty());
        assert!(watch.observe(None, &settings, at(9)).is_empty());
        let news = watch.observe(None, &settings, at(10));
        assert_eq!(news.began[0].kind, Kind::Controller);
        assert_eq!(news.began[0].since, at(0));
        assert!(watch.observe(None, &settings, at(60)).is_empty());
        let news = watch.observe(Some(&Observation::default()), &settings, at(61));
        assert_eq!(news.over.len(), 1);
        assert!(watch.open.is_empty());
    }

    #[test]
    fn a_short_failure_is_never_told() {
        let (mut watch, settings) = (Watch::default(), Settings::default());
        watch.observe(None, &settings, at(0));
        assert!(
            watch
                .observe(Some(&unreachable(&["plug"])), &settings, at(5))
                .is_empty()
        );
        assert_eq!(names(&watch.open), ["plug"]);
        assert!(
            watch
                .observe(Some(&unreachable(&[])), &settings, at(100))
                .is_empty()
        );
        assert!(watch.open.is_empty());
    }

    #[test]
    fn an_unreachable_device_waits_also_while_the_controller_is_silent() {
        let (mut watch, settings) = (Watch::default(), Settings::default());
        watch.observe(Some(&unreachable(&["plug", "door"])), &settings, at(0));
        watch.observe(None, &settings, at(1));
        let news = watch.observe(Some(&unreachable(&["plug"])), &settings, at(120));
        assert_eq!(names(&news.began), ["plug"]);
        assert!(news.over.is_empty());
    }

    #[test]
    fn a_room_that_does_not_get_warm_is_told_but_not_one_that_does() {
        let (mut watch, settings) = (Watch::default(), Settings::default());
        let mut see = |current, target, paused, minute| {
            let seen = room(current, target, paused);
            watch.observe(Some(&seen), &settings, at(minute))
        };
        assert!(see(17.0, 21.0, false, 0).is_empty());
        // It gets warmer, slowly: the wait begins anew.
        assert!(see(17.4, 21.0, false, 170).is_empty());
        assert!(see(17.5, 21.0, false, 340).is_empty());
        let news = see(17.5, 21.0, false, 350);
        assert_eq!(news.began[0].kind, Kind::Heating);
        assert_eq!(news.began[0].room.as_deref(), Some("Bad"));
        assert!(see(17.4, 21.0, false, 400).is_empty());
        assert_eq!(see(18.0, 21.0, false, 460).over.len(), 1);
    }

    #[test]
    fn an_open_window_or_a_lowered_target_is_no_trouble() {
        let (mut watch, settings) = (Watch::default(), Settings::default());
        for (current, target, paused, minute) in [
            (17.0, 21.0, true, 0),
            (15.0, 21.0, true, 400),
            (17.0, 17.0, false, 401),
            (17.0, 18.0, false, 900),
            // The target was raised only just now.
            (17.0, 21.0, false, 901),
        ] {
            let seen = room(current, target, paused);
            assert!(watch.observe(Some(&seen), &settings, at(minute)).is_empty());
        }
        assert!(watch.open.is_empty());
    }

    #[test]
    fn after_a_restart_a_known_trouble_is_not_told_again() {
        let settings = Settings::default();
        let mut before = Watch::default();
        let seen = room(17.0, 21.0, false);
        before.observe(Some(&seen), &settings, at(0));
        before.observe(Some(&seen), &settings, at(200));
        let mut watch = Watch::new(before.open);
        for minute in [201, 202, 500] {
            assert!(watch.observe(Some(&seen), &settings, at(minute)).is_empty());
            assert_eq!(watch.open.len(), 1, "{minute}");
        }
    }

    #[test]
    fn what_is_switched_off_is_not_watched() {
        let settings = Settings {
            devices: false,
            ..Settings::default()
        };
        let mut watch = Watch::default();
        let seen = unreachable(&["plug"]);
        watch.observe(Some(&seen), &Settings::default(), at(0));
        assert!(watch.observe(Some(&seen), &settings, at(500)).is_empty());
        assert!(watch.open.is_empty());
    }
}
