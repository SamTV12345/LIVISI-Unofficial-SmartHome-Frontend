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
}

/// The kind of an [`Ability`], without its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbilityKind {
    Switch,
    Thermostat,
    Contact,
    Light,
}

impl Ability {
    pub fn kind(&self) -> AbilityKind {
        match self {
            Self::Switch { .. } => AbilityKind::Switch,
            Self::Thermostat { .. } => AbilityKind::Thermostat,
            Self::Contact { .. } => AbilityKind::Contact,
            Self::Light { .. } => AbilityKind::Light,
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
