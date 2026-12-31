//! The watchdog wired to the home and to the messages.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use livisi_events::EventBus;
use livisi_home::application::{FailureKind, HomeService};
use livisi_home::domain::home::DeviceStore;
use livisi_notifications::application::NotificationService;
use livisi_sentry::domain as sentry;
use livisi_watchdog::{Climate, Device, House, Messenger, Observation, Settings, WatchdogService};
use serde_json::Value;

use crate::event_bus::GatewayMessage;

const CHECK: Duration = Duration::from_secs(60);
/// A controller that takes longer to answer does not really answer.
const ANSWER: Duration = Duration::from_secs(20);
/// The room climate; it has the temperature and the target of a room.
const CLIMATE: &str = "VRCC";

pub struct Home(pub HomeService);

fn device_of(id: &str, device: &DeviceStore) -> Device {
    Device {
        id: id.to_owned(),
        name: device
            .config
            .as_ref()
            .and_then(|config| config.name.clone())
            .unwrap_or_else(|| id.to_owned()),
        room: device
            .location_data
            .as_ref()
            .map(|location| location.config.name.clone()),
    }
}

/// A value of a capability, by the name of the property.
fn value(device: &DeviceStore, property: &str) -> Option<Value> {
    let states = device.capability_state.as_ref()?;
    let state = states
        .0
        .iter()
        .find_map(|capability| capability.state.as_ref()?.get(property))?;
    serde_json::to_value(state).ok()?.get("value").cloned()
}

fn number(device: &DeviceStore, property: &str) -> Option<f32> {
    value(device, property)?.as_f64().map(|value| value as f32)
}

#[async_trait]
impl House for Home {
    async fn look(&self) -> Option<Observation> {
        let states = match tokio::time::timeout(ANSWER, self.0.device_states()).await {
            Ok(Ok(states)) => states,
            // Without a controller nobody can be silent.
            Ok(Err(error)) if error.kind() != FailureKind::Upstream => {
                return Some(Observation::default());
            }
            Ok(Err(_)) | Err(_) => return None,
        };
        let unreachable: Vec<String> = states.unreachable().map(ToOwned::to_owned).collect();
        Some(self.0.read(|home| {
            let paused_rooms: Vec<&String> = home
                .devices
                .values()
                .filter(|device| value(device, "windowReductionActive") == Some(Value::Bool(true)))
                .filter_map(|device| device.location.as_ref())
                .collect();
            Observation {
                unreachable: unreachable
                    .iter()
                    .filter_map(|id| Some(device_of(id, home.devices.get(id)?)))
                    .collect(),
                climates: home
                    .devices
                    .iter()
                    .filter(|(_, device)| device.r#type == CLIMATE)
                    .filter_map(|(id, device)| {
                        Some(Climate {
                            device: device_of(id, device),
                            current: number(device, "temperature")?,
                            target: number(device, "setpointTemperature")?,
                            paused: device
                                .location
                                .as_ref()
                                .is_some_and(|room| paused_rooms.contains(&room)),
                        })
                    })
                    .collect(),
            }
        }))
    }
}

pub struct Messages {
    pub notifications: Arc<NotificationService>,
    pub bus: Arc<EventBus>,
}

#[async_trait]
impl Messenger for Messages {
    async fn tell(&self, title: &str, text: &str, settings: &Settings) {
        self.notifications
            .tell(title, text, settings.push, settings.sms)
            .await;
        if settings.sentry {
            let message = GatewayMessage(sentry::GatewayMessage {
                title: title.to_owned(),
                text: text.to_owned(),
                occurred_at: chrono::Utc::now().to_rfc3339(),
            });
            if let Err(error) = self.bus.publish(&message).await {
                log::error!("Could not queue '{title}' for the sentry mode's provider: {error}");
            }
        }
    }
}

pub fn spawn(watchdog: Arc<WatchdogService>) {
    tokio::spawn(async move {
        let mut check = tokio::time::interval(CHECK);
        check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            check.tick().await;
            watchdog.check(chrono::Utc::now()).await;
        }
    });
}
