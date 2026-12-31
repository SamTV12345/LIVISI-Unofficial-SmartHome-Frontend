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

mod motion;

use motion::Movements;

/// Plug sockets and in-wall switches: they have an `onState`.
const SWITCH_TYPES: [&str; 4] = ["PSS", "PSSO", "ISS", "ISS2"];
/// The room climate control holds the setpoint in `setpointTemperature`.
const THERMOSTAT_TYPE: &str = "VRCC";
/// A radiator thermostat with a thermostat actuator keeps its own setpoint in `pointTemperature`
/// (checked against a real one). One without it only reports and is left out.
const RADIATOR_TYPE: &str = "RST";
const RADIATOR_SETPOINT: &str = "pointTemperature";
const CONTACT_TYPE: &str = "WDS";
/// The first and the second generation of the smoke detector.
const SMOKE_TYPES: [&str; 2] = ["WSD", "WSD2"];
/// The motion detectors for inside and outside.
const MOTION_TYPES: [&str; 2] = ["WMD", "WMDO"];
/// Goes up with every movement.
const MOTION_COUNT: &str = "motionDetectedCount";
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

/// What the device says about itself, rather than about what it measures.
fn own_state(device: &DeviceStore, key: &str) -> Option<bool> {
    match field(device.state.as_ref()?.get(key)?)? {
        FieldValue::BooleanValue(value) => Some(*value),
        _ => None,
    }
}

fn reachable(device: &DeviceStore) -> bool {
    own_state(device, "isReachable") != Some(false)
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
fn expose(id: &str, device: &DeviceStore, movements: &Movements) -> Option<ExposedDevice> {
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
        kind if SMOKE_TYPES.contains(&kind) => Ability::Smoke {
            alarm: boolean(device, "isSmokeAlarm")?,
            battery_low: own_state(device, "isBatteryLow") == Some(true),
        },
        kind if MOTION_TYPES.contains(&kind) => {
            number(device, MOTION_COUNT)?;
            Ability::Motion {
                detected: movements.recent(id),
            }
        }
        kind if kind == DIMMER_TYPE || HUE_LIGHT_TYPES.contains(&kind) => light(device)?,
        _ => return None,
    };
    let humidity = number(device, "humidity").map(|percent| Ability::Humidity { percent });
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
        abilities: std::iter::once(ability).chain(humidity).collect(),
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
    movements: Movements,
}

impl ShcHomeAccess {
    pub(crate) fn new(home: HomeService, changes: &ChangeBus) -> Self {
        Self {
            home,
            movements: changes.movements.clone(),
        }
    }
}

#[async_trait]
impl HomeAccess for ShcHomeAccess {
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError> {
        let mut devices: Vec<ExposedDevice> = self.home.read(|home| {
            home.devices
                .iter()
                .filter_map(|(id, device)| expose(id, device, &self.movements))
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
    movements: Movements,
}

/// What a motion detector had counted before an event was applied to the home.
pub(crate) struct CountBefore(Option<f32>);

impl ChangeBus {
    pub(crate) fn new() -> Self {
        Self {
            sender: broadcast::channel(256).0,
            movements: Movements::default(),
        }
    }

    /// To be asked before the event of `source` (`/capability/...`) is applied, and handed to
    /// [`Self::device_changed`] afterwards.
    pub(crate) fn count_before(home: &HomeService, source: &str) -> CountBefore {
        CountBefore(home.read(|home| {
            home.devices
                .values()
                .filter(|device| MOTION_TYPES.contains(&device.r#type.as_str()))
                .find(|device| {
                    let capabilities = device.capabilities.as_ref();
                    capabilities.is_some_and(|all| all.iter().any(|one| one == source))
                })
                .and_then(|device| number(device, MOTION_COUNT))
        }))
    }

    /// Tells the listeners how a device is now, and once more when its movement is over.
    pub(crate) fn device_changed(&self, home: &HomeService, id: &str, before: &CountBefore) {
        // The count starts again at 0 at some point, so any other count is a movement. An event
        // about something else, such as the brightness, leaves it as it was.
        let moved = home.read(|home| {
            home.devices
                .get(id)
                .filter(|device| MOTION_TYPES.contains(&device.r#type.as_str()))
                .and_then(|device| number(device, MOTION_COUNT))
                .is_some_and(|now| before.0 != Some(now))
        });
        if moved {
            self.movements.saw(id);
            let (bus, home, id) = (self.clone(), home.clone(), id.to_owned());
            tokio::spawn(async move {
                tokio::time::sleep(motion::HOLD).await;
                // With another movement in between, the task of that one tells.
                if !bus.movements.recent(&id) {
                    bus.publish_device(&home, &id);
                }
            });
        }
        self.publish_device(home, id);
    }

    fn publish_device(&self, home: &HomeService, id: &str) {
        let device = home.read(|home| {
            let device = home.devices.get(id)?;
            expose(id, device, &self.movements)
        });
        if let Some(device) = device {
            self.publish(StateChange::Changed(device));
        }
    }

    /// Nobody listening is fine: nothing is kept for later.
    fn publish(&self, change: StateChange) {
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
