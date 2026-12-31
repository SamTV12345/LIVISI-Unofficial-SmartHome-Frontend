use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures::lock::Mutex;
use serde::{Deserialize, Serialize};

use crate::domain::{Kind, News, Observation, Settings, Trouble, Watch};

/// The home, as it is right now.
#[async_trait]
pub trait House: Send + Sync {
    /// `None` when the controller does not answer.
    async fn look(&self) -> Option<Observation>;
}

/// Tells people, in the ways the settings name.
#[async_trait]
pub trait Messenger: Send + Sync {
    async fn tell(&self, title: &str, text: &str, settings: &Settings);
}

/// What outlives a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub settings: Settings,
    pub open: Vec<Trouble>,
}

#[async_trait]
pub trait WatchdogStore: Send + Sync {
    async fn load(&self) -> Result<Kept, String>;
    async fn save(&self, kept: &Kept) -> Result<(), String>;
}

struct State {
    settings: Settings,
    watch: Watch,
}

pub struct WatchdogService {
    house: Arc<dyn House>,
    messenger: Arc<dyn Messenger>,
    store: Arc<dyn WatchdogStore>,
    /// One look at a time, or two would tell the same.
    state: Mutex<State>,
}

impl WatchdogService {
    pub async fn new(
        house: Arc<dyn House>,
        messenger: Arc<dyn Messenger>,
        store: Arc<dyn WatchdogStore>,
    ) -> Result<Self, String> {
        let Kept { settings, open } = store.load().await?;
        Ok(Self {
            house,
            messenger,
            store,
            state: Mutex::new(State {
                settings,
                watch: Watch::new(open),
            }),
        })
    }

    pub async fn current(&self) -> Kept {
        self.state.lock().await.kept()
    }

    pub async fn change_settings(&self, settings: Settings) -> Result<Kept, String> {
        let mut state = self.state.lock().await;
        let kept = Kept {
            settings: settings.clone(),
            ..state.kept()
        };
        self.store.save(&kept).await?;
        state.settings = settings;
        Ok(kept)
    }

    /// Looks how the home is, and tells what is new about it.
    pub async fn check(&self, now: DateTime<Utc>) {
        let seen = self.house.look().await;
        let mut state = self.state.lock().await;
        let State { settings, watch } = &mut *state;
        let before = watch.open.clone();
        let news = watch.observe(seen.as_ref(), settings, now);
        if watch.open != before {
            // Not kept, a trouble would be told again after a restart; that is no reason to be silent.
            if let Err(error) = self.store.save(&state.kept()).await {
                log::error!("The watchdog could not keep what it noticed: {error}");
            }
        }
        if !news.is_empty() {
            for (title, text) in messages(&news, now) {
                log::warn!("{title}: {text}");
                self.messenger.tell(&title, &text, &state.settings).await;
            }
        }
    }
}

impl State {
    fn kept(&self) -> Kept {
        Kept {
            settings: self.settings.clone(),
            open: self.watch.open.clone(),
        }
    }
}

fn place(trouble: &Trouble) -> String {
    match &trouble.room {
        Some(room) => format!("{} ({room})", trouble.name),
        None => trouble.name.clone(),
    }
}

fn duration(trouble: &Trouble, now: DateTime<Utc>) -> String {
    let minutes = (now - trouble.since).num_minutes();
    match minutes {
        ..120 => format!("{minutes} Minuten"),
        120..2880 => format!("{} Stunden", minutes / 60),
        _ => format!("{} Tagen", minutes / 1440),
    }
}

/// One message for each kind, as a power cut takes many devices at once.
fn messages(news: &News, now: DateTime<Utc>) -> Vec<(String, String)> {
    let mut messages = Vec::new();
    for (troubles, over) in [(&news.began, false), (&news.over, true)] {
        for kind in [Kind::Controller, Kind::Device, Kind::Heating] {
            let of_kind: Vec<&Trouble> = troubles.iter().filter(|t| t.kind == kind).collect();
            let Some(first) = of_kind.first() else {
                continue;
            };
            let places = of_kind
                .iter()
                .map(|trouble| place(trouble))
                .collect::<Vec<_>>()
                .join(", ");
            let (title, text) = match (kind, over) {
                (Kind::Controller, false) => (
                    "Zentrale antwortet nicht",
                    format!(
                        "Die Zentrale antwortet seit {} nicht mehr.",
                        duration(first, now)
                    ),
                ),
                (Kind::Controller, true) => (
                    "Zentrale wieder da",
                    "Die Zentrale antwortet wieder.".to_owned(),
                ),
                (Kind::Device, false) => (
                    "Gerät nicht erreichbar",
                    format!("Die Zentrale erreicht nicht: {places}"),
                ),
                (Kind::Device, true) => ("Gerät wieder da", format!("Wieder erreichbar: {places}")),
                (Kind::Heating, false) => (
                    "Raum wird nicht warm",
                    format!("Trotz höherer Solltemperatur wird es nicht wärmer: {places}"),
                ),
                (Kind::Heating, true) => (
                    "Raum wird wieder warm",
                    format!("Es wird wieder wärmer oder die Solltemperatur ist erreicht: {places}"),
                ),
            };
            messages.push((title.to_owned(), text));
        }
    }
    messages
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as SyncMutex;

    use chrono::Duration;

    use super::*;
    use crate::domain::Device;

    #[derive(Default)]
    struct Fake {
        seen: SyncMutex<Option<Observation>>,
        told: SyncMutex<Vec<(String, String)>>,
        kept: SyncMutex<Kept>,
    }

    #[async_trait]
    impl House for Fake {
        async fn look(&self) -> Option<Observation> {
            self.seen.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl Messenger for Fake {
        async fn tell(&self, title: &str, text: &str, _: &Settings) {
            let mut told = self.told.lock().unwrap();
            told.push((title.to_owned(), text.to_owned()));
        }
    }

    #[async_trait]
    impl WatchdogStore for Fake {
        async fn load(&self) -> Result<Kept, String> {
            Ok(self.kept.lock().unwrap().clone())
        }
        async fn save(&self, kept: &Kept) -> Result<(), String> {
            *self.kept.lock().unwrap() = kept.clone();
            Ok(())
        }
    }

    async fn service(fake: &Arc<Fake>) -> WatchdogService {
        WatchdogService::new(fake.clone(), fake.clone(), fake.clone())
            .await
            .unwrap()
    }

    fn device(name: &str, room: Option<&str>) -> Device {
        Device {
            id: name.into(),
            name: name.into(),
            room: room.map(Into::into),
        }
    }

    #[tokio::test]
    async fn many_devices_are_told_in_one_message_and_not_again_after_a_restart() {
        let fake = Arc::new(Fake::default());
        *fake.seen.lock().unwrap() = Some(Observation {
            unreachable: vec![device("Lampe", Some("Bad")), device("PC", None)],
            ..Observation::default()
        });
        let start = DateTime::UNIX_EPOCH;
        let watchdog = service(&fake).await;
        watchdog.check(start).await;
        watchdog.check(start + Duration::hours(2)).await;
        let expected = (
            "Gerät nicht erreichbar".to_owned(),
            "Die Zentrale erreicht nicht: Lampe (Bad), PC".to_owned(),
        );
        assert_eq!(*fake.told.lock().unwrap(), [expected]);

        let again = service(&fake).await;
        again.check(start + Duration::hours(3)).await;
        assert_eq!(fake.told.lock().unwrap().len(), 1);
        assert_eq!(again.current().await.open.len(), 2);
    }

    #[tokio::test]
    async fn the_message_says_for_how_long_the_controller_is_silent() {
        let fake = Arc::new(Fake::default());
        let watchdog = service(&fake).await;
        watchdog.check(DateTime::UNIX_EPOCH).await;
        watchdog
            .check(DateTime::UNIX_EPOCH + Duration::minutes(11))
            .await;
        let told = fake.told.lock().unwrap();
        assert_eq!(
            told[0].1,
            "Die Zentrale antwortet seit 11 Minuten nicht mehr."
        );
    }

    #[tokio::test]
    async fn changed_settings_are_kept() {
        let fake = Arc::new(Fake::default());
        let watchdog = service(&fake).await;
        let settings = Settings {
            heating: false,
            sms: true,
            ..Settings::default()
        };
        watchdog.change_settings(settings.clone()).await.unwrap();
        assert_eq!(service(&fake).await.current().await.settings, settings);
    }
}
