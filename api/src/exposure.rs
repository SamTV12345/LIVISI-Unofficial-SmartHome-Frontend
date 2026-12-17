//! Exposure wired to the home: what a LIVISI device can do in the neutral
//! terms of `livisi-exposure`, how a command becomes an action of the SHC,
//! and the in-memory stream of changes. This is the only place that knows
//! both sides.

use std::collections::HashMap;

use async_trait::async_trait;
use livisi_exposure::application::{AccessError, HomeAccess, StateChanges, StateStream};
use livisi_exposure::domain::{Ability, Command, DeviceId, ExposedDevice, StateChange};
use livisi_home::application::HomeService;
use livisi_home::domain::action::ActionPost;
use livisi_home::domain::capability::CapValueType;
use livisi_home::domain::home::DeviceStore;
use livisi_home::domain::interaction::{FieldValue, ValueItem};
use livisi_home::domain::livisi_response_type::LivisResponseType;
use tokio::sync::broadcast;

/// Plug sockets and in-wall switches: they have an `onState`.
const SWITCH_TYPES: [&str; 4] = ["PSS", "PSSO", "ISS", "ISS2"];
/// The room climate control holds the setpoint; a single radiator thermostat is read only.
const THERMOSTAT_TYPE: &str = "VRCC";
const CONTACT_TYPE: &str = "WDS";

fn value_of<'a>(device: &'a DeviceStore, key: &str) -> Option<(&'a str, &'a CapValueType)> {
    device
        .capability_state
        .as_ref()?
        .0
        .iter()
        .find_map(|capability| Some((capability.id.as_str(), capability.state.as_ref()?.get(key)?)))
}

fn field(value: &CapValueType) -> Option<&FieldValue> {
    match value {
        CapValueType::CapabilityInnerVal(inner) => inner.value.value.as_ref(),
        CapValueType::CapValueItem(item) => item.value.as_ref(),
    }
}

fn boolean(device: &DeviceStore, key: &str) -> Option<bool> {
    match field(value_of(device, key)?.1)? {
        FieldValue::BooleanValue(value) => Some(*value),
        _ => None,
    }
}

fn number(device: &DeviceStore, key: &str) -> Option<f32> {
    match field(value_of(device, key)?.1)? {
        FieldValue::FloatValue(value) => Some(*value),
        FieldValue::IntegerValue(value) => Some(*value as f32),
        _ => None,
    }
}

fn reachable(device: &DeviceStore) -> bool {
    match device
        .state
        .as_ref()
        .and_then(|state| state.get("isReachable"))
    {
        Some(value) => !matches!(field(value), Some(FieldValue::BooleanValue(false))),
        None => true,
    }
}

/// The device in neutral terms, or `None` when it has nothing to expose.
pub(crate) fn expose(id: &str, device: &DeviceStore) -> Option<ExposedDevice> {
    let ability = match device.r#type.as_str() {
        kind if SWITCH_TYPES.contains(&kind) => Ability::Switch {
            on: boolean(device, "onState")?,
        },
        THERMOSTAT_TYPE => {
            let current = number(device, "temperature");
            let target = number(device, "setpointTemperature");
            if current.is_none() && target.is_none() {
                return None;
            }
            Ability::Thermostat { current, target }
        }
        CONTACT_TYPE => Ability::Contact {
            open: boolean(device, "isOpen")?,
        },
        _ => return None,
    };
    Some(ExposedDevice {
        id: DeviceId(id.to_owned()),
        name: device
            .config
            .as_ref()
            .and_then(|config| config.name.clone())
            .unwrap_or_else(|| id.to_owned()),
        room: device
            .location_data
            .as_ref()
            .map(|location| location.config.name.clone()),
        abilities: vec![ability],
        reachable: reachable(device),
    })
}

/// The SHC action that carries out `command` on `device`.
fn action_for(device: &DeviceStore, command: Command) -> Result<ActionPost, AccessError> {
    let (key, value, namespace) = match command {
        Command::SetSwitch(on) => (
            "onState",
            FieldValue::BooleanValue(on),
            device.product.clone(),
        ),
        Command::SetTarget(target) => (
            "setpointTemperature",
            FieldValue::FloatValue(target),
            format!("core.{}", device.manufacturer),
        ),
    };
    let (capability, _) = value_of(device, key)
        .ok_or_else(|| AccessError(format!("the device has no {key} to change")))?;
    Ok(ActionPost {
        r#type: "SetState".to_owned(),
        id: capability.to_owned(),
        namespace,
        target: format!("/capability/{capability}"),
        params: Some(HashMap::from([(
            key.to_owned(),
            ValueItem {
                r#type: "Constant".to_owned(),
                value: Some(value),
            },
        )])),
    })
}

/// [`HomeAccess`] on top of the home's cache and the SHC.
#[derive(Clone)]
pub(crate) struct ShcHomeAccess {
    home: HomeService,
}

impl ShcHomeAccess {
    pub(crate) fn new(home: HomeService) -> Self {
        Self { home }
    }
}

#[async_trait]
impl HomeAccess for ShcHomeAccess {
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError> {
        let mut devices: Vec<ExposedDevice> = self.home.read(|home| {
            home.devices
                .iter()
                .filter_map(|(id, device)| expose(id, device))
                .collect()
        });
        devices.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        Ok(devices)
    }

    async fn send(&self, device: &DeviceId, command: Command) -> Result<(), AccessError> {
        let action = self.home.read(|home| {
            let device = home
                .devices
                .get(&device.0)
                .ok_or_else(|| AccessError("no such device".to_owned()))?;
            action_for(device, command)
        })?;
        match self.home.post_action(action).await {
            Ok(LivisResponseType::Ok(_)) => Ok(()),
            Ok(LivisResponseType::Err(error)) => Err(AccessError(error.description)),
            Err(error) => Err(AccessError(error.to_string())),
        }
    }
}

/// Changes of the home, kept in memory. A listener that falls behind is told
/// to read everything again rather than being handed a stale partial story.
#[derive(Clone)]
pub(crate) struct ChangeBus {
    sender: broadcast::Sender<StateChange>,
}

impl ChangeBus {
    pub(crate) fn new() -> Self {
        Self {
            sender: broadcast::channel(256).0,
        }
    }

    /// Nobody listening is fine: nothing is kept for later.
    pub(crate) fn publish(&self, change: StateChange) {
        let _ = self.sender.send(change);
    }
}

impl StateChanges for ChangeBus {
    fn subscribe(&self) -> Box<dyn StateStream> {
        Box::new(Subscription {
            receiver: self.sender.subscribe(),
        })
    }
}

struct Subscription {
    receiver: broadcast::Receiver<StateChange>,
}

#[async_trait]
impl StateStream for Subscription {
    async fn next(&mut self) -> Option<StateChange> {
        match self.receiver.recv().await {
            Ok(change) => Some(change),
            Err(broadcast::error::RecvError::Lagged(_)) => Some(StateChange::Resync),
            Err(broadcast::error::RecvError::Closed) => None,
        }
    }
}

#[cfg(test)]
mod tests;
