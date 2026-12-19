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
/// The room climate control holds the setpoint in `setpointTemperature`.
const THERMOSTAT_TYPE: &str = "VRCC";
/// A radiator thermostat with a thermostat actuator keeps its own setpoint in `pointTemperature`
/// (checked against a real one). One without it only reports and is left out.
const RADIATOR_TYPE: &str = "RST";
const RADIATOR_SETPOINT: &str = "pointTemperature";
const CONTACT_TYPE: &str = "WDS";
/// The in-wall dimmer: a `dimLevel` from 0 to 100.
const DIMMER_TYPE: &str = "ISD2";
/// Philips Hue lights behind the controller. A Luminaire has an upper and a lower light with
/// capabilities of their own, so it is left out: one light cannot stand for both.
const HUE_LIGHT_TYPES: [&str; 5] = [
    "OnOffLight",
    "DimmableLight",
    "ColorTemperatureLight",
    "ColorLight",
    "ExtendedColorLight",
];
/// Like the web UI, commands to Hue lights go out in the controller's namespace.
const HUE_NAMESPACE: &str = "core.RWE";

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

fn percent(value: f32) -> u8 {
    value.round().clamp(0.0, 100.0) as u8
}

/// A dimmer or a Hue light, or `None` when it reports nothing a light needs.
fn light(device: &DeviceStore) -> Option<Ability> {
    if device.r#type == DIMMER_TYPE {
        let level = percent(number(device, "dimLevel")?);
        return Some(Ability::Light {
            on: level > 0,
            brightness: Some(level),
        });
    }
    let brightness = number(device, "brightness").map(percent);
    let on = boolean(device, "onOff").or(brightness.map(|level| level > 0))?;
    Some(Ability::Light { on, brightness })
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
        RADIATOR_TYPE => {
            let target = number(device, RADIATOR_SETPOINT)?;
            Ability::Thermostat {
                current: number(device, "temperature"),
                target: Some(target),
            }
        }
        CONTACT_TYPE => Ability::Contact {
            open: boolean(device, "isOpen")?,
        },
        kind if kind == DIMMER_TYPE || HUE_LIGHT_TYPES.contains(&kind) => light(device)?,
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

/// What a command changes on the device: the state to set, its new value and the namespace the
/// controller expects the command in.
fn change_for(
    device: &DeviceStore,
    command: Command,
) -> Result<(&'static str, FieldValue, String), AccessError> {
    let own = || device.product.clone();
    let light_namespace = || {
        if device.r#type == DIMMER_TYPE {
            own()
        } else {
            HUE_NAMESPACE.to_owned()
        }
    };
    // A light without a switch of its own is on when its brightness is above 0.
    let level = |on: bool| FieldValue::IntegerValue(if on { 100 } else { 0 });
    Ok(match command {
        Command::SetSwitch(on) => ("onState", FieldValue::BooleanValue(on), own()),
        Command::SetTarget(target) => (
            if device.r#type == RADIATOR_TYPE {
                RADIATOR_SETPOINT
            } else {
                "setpointTemperature"
            },
            FieldValue::FloatValue(target),
            format!("core.{}", device.manufacturer),
        ),
        Command::SetBrightness(percent) => {
            let key = if device.r#type == DIMMER_TYPE {
                "dimLevel"
            } else {
                "brightness"
            };
            (
                key,
                FieldValue::IntegerValue(percent.into()),
                light_namespace(),
            )
        }
        Command::SetLight(on) => {
            if device.r#type == DIMMER_TYPE {
                ("dimLevel", level(on), light_namespace())
            } else if value_of(device, "onOff").is_some() {
                ("onOff", FieldValue::BooleanValue(on), light_namespace())
            } else {
                ("brightness", level(on), light_namespace())
            }
        }
    })
}

/// The SHC action that carries out `command` on `device`.
fn action_for(device: &DeviceStore, command: Command) -> Result<ActionPost, AccessError> {
    let (key, value, namespace) = change_for(device, command)?;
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
