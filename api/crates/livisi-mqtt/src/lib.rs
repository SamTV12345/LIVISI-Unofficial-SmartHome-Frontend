//! Adapter: offers the devices selected for `mqtt` to an MQTT broker. They are announced in the way
//! Home Assistant finds them by itself. The gateway only opens a connection to the broker; nobody
//! can connect to the gateway for this.

mod messages;
mod session;
mod settings;

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::{ExposedDevice, Protocol};
use tokio::sync::Notify;
use tokio::time::Interval;

pub use settings::Settings;

/// How often the selection and the settings are looked at, besides being told of a change.
const CHECK: Duration = Duration::from_secs(5);

pub(crate) fn protocol() -> Protocol {
    Protocol::new("mqtt").expect("mqtt is a valid protocol name")
}

/// Whether MQTT can carry the device. It can say anything.
pub fn supports(device: &ExposedDevice) -> bool {
    !device.abilities.is_empty()
}

/// How the connection to the broker is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Status {
    pub connected: bool,
    /// Why it is not, if it was tried.
    pub error: Option<String>,
}

/// Lets the settings page see the connection and say that the settings changed.
#[derive(Clone, Default)]
pub struct MqttControl {
    status: Arc<Mutex<Status>>,
    changed: Arc<Notify>,
}

impl MqttControl {
    pub fn status(&self) -> Status {
        let status = self.status.lock().unwrap_or_else(PoisonError::into_inner);
        status.clone()
    }

    pub fn settings_changed(&self) {
        self.changed.notify_one();
    }

    pub(crate) fn set(&self, status: Status) {
        *self.status.lock().unwrap_or_else(PoisonError::into_inner) = status;
    }

    /// Until something may have changed.
    pub(crate) async fn wait_until(&self, check: &mut Interval) {
        tokio::select! {
            _ = check.tick() => {}
            () = self.changed.notified() => {}
        }
    }
}

/// Starts the adapter; it runs until the process ends.
pub fn spawn(service: Arc<ExposureService>, store: Arc<dyn ProtocolStore>) -> MqttControl {
    let control = MqttControl::default();
    tokio::spawn(supervise(service, store, control.clone()));
    control
}

async fn supervise(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    control: MqttControl,
) {
    let mut check = tokio::time::interval(CHECK);
    loop {
        if service.is_enabled(&protocol()) {
            match Settings::load(store.as_ref()).await {
                Ok(settings) if settings.host.is_empty() => {}
                Ok(settings) => {
                    session::run(&service, &store, &control, settings).await;
                    control.set(Status::default());
                    // Whatever ended it may already ask for a new one.
                    continue;
                }
                Err(error) => log::warn!("MQTT cannot read its settings: {error}"),
            }
        }
        control.wait_until(&mut check).await;
    }
}

#[cfg(test)]
mod tests;
