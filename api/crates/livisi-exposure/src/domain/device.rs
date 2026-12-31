/// The id a device has in the home. Opaque here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(pub String);

impl From<&str> for DeviceId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

/// Names a protocol, e.g. `matter`. Lower case letters, digits and `-`, so it is safe as a key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Protocol(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolError(pub String);

impl Protocol {
    pub fn new(name: &str) -> Result<Self, ProtocolError> {
        let valid = !name.is_empty()
            && name.len() <= 32
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if valid {
            Ok(Self(name.to_owned()))
        } else {
            Err(ProtocolError(format!("{name:?} is not a protocol name")))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a device can do or tell, in the home's terms and without a protocol.
#[derive(Debug, Clone, PartialEq)]
pub enum Ability {
    /// A plug socket or relay.
    Switch { on: bool },
    /// A heating thermostat; either value can be unknown.
    Thermostat {
        current: Option<f32>,
        target: Option<f32>,
    },
    /// A window or door contact. Read only.
    Contact { open: bool },
    /// A light. `brightness` is a percentage (0-100) and `None` for a light that can only be switched.
    Light { on: bool, brightness: Option<u8> },
    /// A smoke detector. Read only.
    Smoke { alarm: bool, battery_low: bool },
    /// A motion detector: whether something moved a moment ago. Read only.
    Motion { detected: bool },
    /// Relative humidity. Read only, and besides something else: the bridges to Matter and HomeKit
    /// go by the first ability of a device.
    Humidity { percent: f32 },
}

/// The kind of an [`Ability`], without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbilityKind {
    Switch,
    Thermostat,
    Contact,
    Light,
    Smoke,
    Motion,
    Humidity,
}

impl Ability {
    pub fn kind(&self) -> AbilityKind {
        match self {
            Self::Switch { .. } => AbilityKind::Switch,
            Self::Thermostat { .. } => AbilityKind::Thermostat,
            Self::Contact { .. } => AbilityKind::Contact,
            Self::Light { .. } => AbilityKind::Light,
            Self::Smoke { .. } => AbilityKind::Smoke,
            Self::Motion { .. } => AbilityKind::Motion,
            Self::Humidity { .. } => AbilityKind::Humidity,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExposedDevice {
    pub id: DeviceId,
    pub name: String,
    pub room: Option<String>,
    pub abilities: Vec<Ability>,
    /// Whether the device answers right now.
    pub reachable: bool,
}

impl ExposedDevice {
    pub fn can(&self, kind: AbilityKind) -> bool {
        self.abilities.iter().any(|ability| ability.kind() == kind)
    }

    /// The name to show in a bridge to another ecosystem (Matter, HomeKit), where several rooms
    /// can otherwise have a same-named device (a "Raumklima" or "Heizkörperthermostat" in every
    /// room, say) that the other ecosystem has no room grouping to tell apart: the room appended
    /// in parentheses, unless the device's own name already names it.
    pub fn friendly_name(&self) -> String {
        match &self.room {
            Some(room) if !self.name.to_lowercase().contains(&room.to_lowercase()) => {
                format!("{} ({room})", self.name)
            }
            _ => self.name.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, room: Option<&str>) -> ExposedDevice {
        ExposedDevice {
            id: DeviceId("device-1".to_owned()),
            name: name.to_owned(),
            room: room.map(ToOwned::to_owned),
            abilities: vec![],
            reachable: true,
        }
    }

    #[test]
    fn friendly_name_appends_the_room_when_the_device_does_not_already_name_it() {
        let it = device("Raumklima", Some("Büro"));
        assert_eq!(it.friendly_name(), "Raumklima (Büro)");
    }

    #[test]
    fn friendly_name_does_not_duplicate_a_room_the_device_name_already_has() {
        let it = device("Heizkörperthermostat Küche", Some("Küche"));
        assert_eq!(it.friendly_name(), "Heizkörperthermostat Küche");
    }

    #[test]
    fn friendly_name_is_unchanged_without_a_room() {
        let it = device("Aussenkamera", None);
        assert_eq!(it.friendly_name(), "Aussenkamera");
    }
}

/// What a listener of a protocol is told.
#[derive(Debug, Clone, PartialEq)]
pub enum StateChange {
    /// A device changed or appeared; this is its whole new state.
    Changed(ExposedDevice),
    Removed(DeviceId),
    /// Changes may have been missed. Read everything again.
    Resync,
}
