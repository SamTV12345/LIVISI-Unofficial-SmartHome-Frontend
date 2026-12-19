//! What is to be restored, and how far it has come.

use std::collections::BTreeSet;

/// Devices made by LIVISI. Others (Hue, Netatmo, cameras) are not brought back by resetting them.
pub const LIVISI_MANUFACTURER: &str = "RWE";

/// Things that are no hardware to reset: the controller itself, what it makes on its own (room
/// climate, notification sender, sunrise and sunset) and the variables a person defined.
const NOT_INCLUDED_BY_HAND: [&str; 6] = [
    "SHC",
    "SHCA",
    "VRCC",
    "NotificationSender",
    "SunriseSunsetSensor",
    "VariableActuator",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub id: String,
    pub name: String,
    /// The controller's room type, passed on when the room has to be created.
    pub kind: String,
}

/// A device as the saved configuration knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlueprintDevice {
    pub serial: String,
    pub manufacturer: String,
    pub kind: String,
    pub name: String,
    /// The id of its room in the saved configuration.
    pub room_id: Option<String>,
}

/// The saved configuration, reduced to what is needed to bring devices back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blueprint {
    pub rooms: Vec<Room>,
    pub devices: Vec<BlueprintDevice>,
}

/// The controller as it is now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub rooms: Vec<Room>,
    pub serials: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// The controller already has it.
    Present,
    /// Reset it, and it will be included.
    Waiting,
    /// Found; name and room are being set.
    Including,
    /// Back, with its old name in its old room.
    Configured,
    Failed(String),
    /// Has to be added in the LIVISI app.
    Manual,
}

impl Status {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Waiting => "waiting",
            Self::Including => "including",
            Self::Configured => "configured",
            Self::Failed(_) => "failed",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub serial: String,
    pub kind: String,
    pub name: String,
    pub room_name: Option<String>,
    pub status: Status,
}

/// Every device of the saved configuration and what is left to do for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub entries: Vec<Entry>,
}

impl Plan {
    pub fn build(blueprint: &Blueprint, target: &Target) -> Self {
        let mut entries: Vec<Entry> = blueprint
            .devices
            .iter()
            .filter(|device| !device.serial.is_empty())
            .filter(|device| !NOT_INCLUDED_BY_HAND.contains(&device.kind.as_str()))
            .map(|device| {
                let status = if target.serials.contains(&device.serial) {
                    Status::Present
                } else if device.manufacturer != LIVISI_MANUFACTURER {
                    Status::Manual
                } else {
                    Status::Waiting
                };
                Entry {
                    serial: device.serial.clone(),
                    kind: device.kind.clone(),
                    name: device.name.clone(),
                    room_name: device
                        .room_id
                        .as_ref()
                        .and_then(|id| blueprint.rooms.iter().find(|room| &room.id == id))
                        .map(|room| room.name.clone()),
                    status,
                }
            })
            .collect();
        entries.sort_by(|a, b| {
            (&a.room_name, &a.name, &a.serial).cmp(&(&b.room_name, &b.name, &b.serial))
        });
        Self { entries }
    }

    pub fn open(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.status, Status::Waiting | Status::Failed(_)))
            .count()
    }

    pub fn entry(&self, serial: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.serial == serial)
    }

    pub fn set_status(&mut self, serial: &str, status: Status) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.serial == serial) {
            entry.status = status;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(serial: &str, kind: &str, manufacturer: &str, room: Option<&str>) -> BlueprintDevice {
        BlueprintDevice {
            serial: serial.into(),
            manufacturer: manufacturer.into(),
            kind: kind.into(),
            name: format!("name of {serial}"),
            room_id: room.map(Into::into),
        }
    }

    fn room(id: &str, name: &str) -> Room {
        Room {
            id: id.into(),
            name: name.into(),
            kind: "Living".into(),
        }
    }

    #[test]
    fn a_device_is_waiting_present_or_manual() {
        let blueprint = Blueprint {
            rooms: vec![room("r1", "Kueche")],
            devices: vec![
                device("S1", "PSS", "RWE", Some("r1")),
                device("S2", "WDS", "RWE", Some("r1")),
                device("S3", "Hue", "Philips", Some("r1")),
            ],
        };
        let target = Target {
            rooms: vec![],
            serials: ["S2".to_string()].into(),
        };
        let plan = Plan::build(&blueprint, &target);
        let status = |serial: &str| plan.entry(serial).unwrap().status.clone();
        assert_eq!(status("S1"), Status::Waiting);
        assert_eq!(status("S2"), Status::Present);
        assert_eq!(status("S3"), Status::Manual);
        assert_eq!(plan.open(), 1);
    }

    #[test]
    fn the_controller_and_what_it_makes_itself_are_left_out() {
        let blueprint = Blueprint {
            rooms: vec![],
            devices: vec![
                device("C", "SHCA", "RWE", None),
                device("V", "VRCC", "RWE", None),
                device("N", "NotificationSender", "RWE", None),
                device("Z", "VariableActuator", "RWE", None),
                device("U", "SunriseSunsetSensor", "RWE", None),
                device("", "PSS", "RWE", None),
                device("S1", "PSS", "RWE", None),
            ],
        };
        let plan = Plan::build(&blueprint, &Target::default());
        assert_eq!(plan.entries.len(), 1);
        assert_eq!(plan.entries[0].serial, "S1");
    }

    #[test]
    fn the_room_name_comes_from_the_saved_rooms_and_the_list_is_sorted_by_room() {
        let blueprint = Blueprint {
            rooms: vec![room("r1", "Bad"), room("r2", "Alpha")],
            devices: vec![
                device("S1", "PSS", "RWE", Some("r1")),
                device("S2", "PSS", "RWE", Some("r2")),
                device("S3", "PSS", "RWE", Some("gone")),
            ],
        };
        let plan = Plan::build(&blueprint, &Target::default());
        let rooms: Vec<_> = plan.entries.iter().map(|e| e.room_name.clone()).collect();
        assert_eq!(rooms, [None, Some("Alpha".into()), Some("Bad".into())]);
    }
}
