//! The "send a message" of a scenario. The controller cannot send anything, but it can switch a
//! state: every such message has one of its own, which nobody sees. The scenario switches it on,
//! the controller switches it off again by itself, and the gateway sends the message.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use livisi_home::application::{ControllerError, HomeService};
use livisi_notifications::application::NotificationService;
use serde_json::{Value, json};

/// Marks the states that belong to a message.
const TAG: &str = "gatewayMessage";
/// The controller sets up what can be switched shortly after it took over the new state.
const PATIENCE: Duration = Duration::from_secs(15);
const RETRY: Duration = Duration::from_millis(500);
/// A new state is not used by any scenario until the user's scenario is saved.
const FRESH: Duration = Duration::from_secs(600);

pub struct Signal {
    pub device: String,
    pub capability: String,
}

#[derive(Clone)]
pub struct ScenarioMessages {
    home: HomeService,
    notifications: Arc<NotificationService>,
    made: Arc<Mutex<HashMap<String, Instant>>>,
}

fn is_signal(tags: Option<&Value>) -> bool {
    tags.and_then(|tags| tags.get(TAG)).is_some()
}

impl ScenarioMessages {
    pub fn new(home: HomeService, notifications: Arc<NotificationService>) -> Self {
        Self {
            home,
            notifications,
            made: Arc::default(),
        }
    }

    /// A new state for a message. `None` if the controller did not get it ready.
    pub async fn create(&self) -> Result<Option<Signal>, ControllerError> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("the system has randomness");
        let device: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        self.made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(device.clone(), Instant::now());
        // What the original app sends for a state of the user's own.
        let body = json!({
            "id": device, "serialNumber": device, "manufacturer": "RWE", "type": "VariableActuator",
            "version": "2.0", "product": "VariableActuator.RWE",
            "config": {"name": "Nachricht", "protocolId": "Virtual"},
            "tags": {TAG: "true"}
        });
        self.home.create_device(body).await?;
        let started = Instant::now();
        loop {
            if let Some(capability) = self.capability_of(&device) {
                return Ok(Some(Signal { device, capability }));
            }
            if started.elapsed() > PATIENCE {
                self.home.delete_device(device).await?;
                return Ok(None);
            }
            tokio::time::sleep(RETRY).await;
            self.home.refresh_devices_and_locations().await;
        }
    }

    fn capability_of(&self, device: &str) -> Option<String> {
        self.home.read(|home| {
            let capabilities = home.devices.get(device)?.capabilities.as_ref()?;
            let link = capabilities.first()?;
            Some(link.trim_start_matches("/capability/").to_owned())
        })
    }

    /// Takes the states out of what the UI shows as devices.
    pub fn hide(&self, all: &mut Value) {
        let messages = self.notifications.current().messages;
        let of_messages = messages.into_iter().filter(|m| m.scenario.is_some());
        let mut hidden: Vec<String> = of_messages.map(|message| message.id).collect();
        if let Some(devices) = all.get_mut("devices").and_then(Value::as_object_mut) {
            let tagged = devices.iter().filter(|(_, d)| is_signal(d.get("tags")));
            hidden.extend(tagged.map(|(id, _)| id.clone()));
            devices.retain(|id, _| !hidden.contains(id));
        }
        if let Some(capabilities) = all.get_mut("capabilities").and_then(Value::as_array_mut) {
            capabilities.retain(|capability| {
                let device = capability.get("device").and_then(Value::as_str);
                let device = device.unwrap_or_default().trim_start_matches("/device/");
                !hidden.iter().any(|id| id == device)
            });
        }
    }

    /// Removes the states and messages that no scenario uses any more.
    pub async fn tidy_up(&self) {
        // Asked anew: with an outdated list a message in use would be lost.
        let used = match self.home.interactions().await {
            Ok(interactions) => serde_json::to_string(&interactions).unwrap_or_default(),
            Err(err) => {
                log::warn!("Could not look for unused messages of scenarios: {err}");
                return;
            }
        };
        if used.is_empty() {
            return;
        }
        let fresh: Vec<String> = {
            let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
            made.retain(|_, at| at.elapsed() < FRESH);
            made.keys().cloned().collect()
        };
        let messages = self.notifications.current().messages;
        for message in messages.iter().filter(|m| m.scenario.is_some()) {
            if !used.contains(&message.trigger.capability) && !fresh.contains(&message.id) {
                let _ = self.notifications.remove_message(&message.id).await;
            }
        }
        let states: Vec<String> = self.home.read(|home| {
            home.devices
                .iter()
                .filter(|(_, device)| is_signal(device.tags.as_ref()))
                .map(|(id, _)| id.clone())
                .collect()
        });
        for device in states {
            let unused = self
                .capability_of(&device)
                .is_none_or(|capability| !used.contains(&capability));
            if unused
                && !fresh.contains(&device)
                && let Err(err) = self.home.delete_device(device).await
            {
                log::warn!("Could not remove an unused message of a scenario: {err}");
            }
        }
    }
}
