//! What is to be restored, and how far it has come.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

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

/// What a scenario points at, in terms that survive a new controller: ids change, serial numbers
/// and capability types do not.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Anchor {
    pub serial: String,
    /// The capability type, or `None` for the device itself.
    pub capability: Option<String>,
}

/// A scenario of the saved configuration, as the controller took it (without id and dates).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scenario {
    pub name: String,
    pub body: Value,
}

/// The saved configuration, reduced to what is needed to bring devices back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blueprint {
    pub rooms: Vec<Room>,
    pub devices: Vec<BlueprintDevice>,
    /// Where each `/device/..` and `/capability/..` link of the saved configuration led.
    pub anchors: BTreeMap<String, Anchor>,
    pub scenarios: Vec<Scenario>,
    /// The display name each capability had; capabilities are named per device function.
    pub capability_names: BTreeMap<Anchor, String>,
}

/// The controller as it is now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub rooms: Vec<Room>,
    pub serials: BTreeSet<String>,
    /// The link each anchor has on this controller.
    pub anchors: BTreeMap<Anchor, String>,
    /// The display name each of its capabilities has now.
    pub capability_names: BTreeMap<Anchor, String>,
    /// Names of its scenarios, trimmed and in lower case.
    pub scenarios: BTreeSet<String>,
}

/// The name under which scenarios are compared.
pub fn scenario_key(name: &str) -> String {
    name.trim().to_lowercase()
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
    pub scenarios: Vec<ScenarioEntry>,
}

/// A scenario and whether it is back. It waits until every device it uses is on the controller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioEntry {
    pub name: String,
    pub status: Status,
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
        let mut scenarios: Vec<ScenarioEntry> = blueprint
            .scenarios
            .iter()
            .map(|scenario| ScenarioEntry {
                name: scenario.name.clone(),
                status: if target.scenarios.contains(&scenario_key(&scenario.name)) {
                    Status::Present
                } else {
                    Status::Waiting
                },
            })
            .collect();
        scenarios.sort_by(|a, b| a.name.cmp(&b.name));
        Self { entries, scenarios }
    }

    pub fn scenarios_waiting(&self) -> usize {
        self.scenarios
            .iter()
            .filter(|scenario| scenario.status == Status::Waiting)
            .count()
    }

    pub fn set_scenario_status(&mut self, name: &str, status: Status) {
        let key = scenario_key(name);
        if let Some(entry) = self
            .scenarios
            .iter_mut()
            .find(|entry| scenario_key(&entry.name) == key)
        {
            entry.status = status;
        }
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

/// The capabilities of a device that carry another name than they had: their link on this
/// controller and the old name. Blank old names are not worth restoring.
pub fn capability_renames(
    serial: &str,
    blueprint: &Blueprint,
    target: &Target,
) -> Vec<(String, String)> {
    blueprint
        .capability_names
        .iter()
        .filter(|(anchor, name)| anchor.serial == serial && !name.trim().is_empty())
        .filter(|(anchor, name)| target.capability_names.get(*anchor) != Some(*name))
        .filter_map(|(anchor, name)| {
            target
                .anchors
                .get(anchor)
                .map(|link| (link.clone(), (*name).clone()))
        })
        .collect()
}

/// Why a scenario cannot be made (yet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unresolved {
    /// It uses a device that is not back on the controller yet.
    NotBack(String),
    /// It points at something the saved configuration does not know either; resetting devices will
    /// not help.
    Unknown(String),
}

/// The scenario with every link to a device or capability pointed at this controller.
pub fn remap(body: &Value, blueprint: &Blueprint, target: &Target) -> Result<Value, Unresolved> {
    match body {
        Value::String(text) if is_link(text) => {
            let anchor = blueprint
                .anchors
                .get(text)
                .ok_or_else(|| Unresolved::Unknown(text.clone()))?;
            target
                .anchors
                .get(anchor)
                .map(|link| Value::String(link.clone()))
                .ok_or_else(|| Unresolved::NotBack(text.clone()))
        }
        Value::Array(items) => items
            .iter()
            .map(|item| remap(item, blueprint, target))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| remap(value, blueprint, target).map(|value| (key.clone(), value)))
            .collect::<Result<serde_json::Map<_, _>, _>>()
            .map(Value::Object),
        other => Ok(other.clone()),
    }
}

/// `/device/<id>` or `/capability/<id>`, nothing more.
fn is_link(text: &str) -> bool {
    ["/device/", "/capability/"].iter().any(|prefix| {
        text.strip_prefix(prefix)
            .is_some_and(|id| !id.is_empty() && !id.contains('/'))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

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
            ..Default::default()
        };
        let target = Target {
            rooms: vec![],
            serials: ["S2".to_string()].into(),
            ..Default::default()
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
            ..Default::default()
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
            ..Default::default()
        };
        let plan = Plan::build(&blueprint, &Target::default());
        let rooms: Vec<_> = plan.entries.iter().map(|e| e.room_name.clone()).collect();
        assert_eq!(rooms, [None, Some("Alpha".into()), Some("Bad".into())]);
    }

    fn anchor(serial: &str, capability: Option<&str>) -> Anchor {
        Anchor {
            serial: serial.into(),
            capability: capability.map(Into::into),
        }
    }

    fn scenario_blueprint() -> Blueprint {
        Blueprint {
            anchors: [
                ("/device/old1".to_string(), anchor("S1", None)),
                ("/capability/oldc".to_string(), anchor("S1", Some("Switch"))),
            ]
            .into(),
            scenarios: vec![Scenario {
                name: "Abends".into(),
                body: json!({
                    "rules": [{"triggers": [{"source": "/capability/oldc"}],
                               "actions": [{"target": "/device/old1", "note": "/location/x"}]}]
                }),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn links_to_devices_and_capabilities_are_pointed_at_the_new_controller() {
        let blueprint = scenario_blueprint();
        let target = Target {
            anchors: [
                (anchor("S1", None), "/device/new1".to_string()),
                (anchor("S1", Some("Switch")), "/capability/newc".to_string()),
            ]
            .into(),
            ..Default::default()
        };
        let body = remap(&blueprint.scenarios[0].body, &blueprint, &target).unwrap();
        assert_eq!(
            body["rules"][0]["triggers"][0]["source"],
            "/capability/newc"
        );
        assert_eq!(body["rules"][0]["actions"][0]["target"], "/device/new1");
        // Links to anything else stay as they are.
        assert_eq!(body["rules"][0]["actions"][0]["note"], "/location/x");
    }

    #[test]
    fn a_scenario_waits_while_a_device_it_uses_is_missing() {
        let blueprint = scenario_blueprint();
        let target = Target {
            anchors: [(anchor("S1", None), "/device/new1".to_string())].into(),
            ..Default::default()
        };
        let missing = remap(&blueprint.scenarios[0].body, &blueprint, &target).unwrap_err();
        assert_eq!(missing, Unresolved::NotBack("/capability/oldc".into()));
    }

    #[test]
    fn a_link_the_saved_configuration_does_not_know_is_not_waited_for() {
        let blueprint = scenario_blueprint();
        let body = json!({"source": "/capability/never-existed"});
        assert_eq!(
            remap(&body, &blueprint, &Target::default()).unwrap_err(),
            Unresolved::Unknown("/capability/never-existed".into())
        );
    }

    #[test]
    fn a_scenario_the_controller_has_is_present_and_the_others_wait() {
        let mut blueprint = scenario_blueprint();
        let target = Target {
            scenarios: [scenario_key("  abends ")].into(),
            ..Default::default()
        };
        assert_eq!(
            Plan::build(&blueprint, &target).scenarios[0].status,
            Status::Present
        );
        blueprint.scenarios[0].name = "Morgens".into();
        let plan = Plan::build(&blueprint, &target);
        assert_eq!(plan.scenarios[0].status, Status::Waiting);
        assert_eq!(plan.scenarios_waiting(), 1);
    }

    #[test]
    fn a_capability_gets_its_old_name_back_only_when_the_name_differs() {
        let switch = anchor("S1", Some("Switch"));
        let dimmer = anchor("S1", Some("Dimmer"));
        let blueprint = Blueprint {
            capability_names: [
                (switch.clone(), "Deckenlicht".to_string()),
                (dimmer.clone(), "Stehlampe".to_string()),
                (anchor("S1", Some("Blank")), "  ".to_string()),
                (anchor("S2", Some("Switch")), "Anderes Geraet".to_string()),
            ]
            .into(),
            ..Default::default()
        };
        let target = Target {
            anchors: [
                (switch.clone(), "/capability/a".to_string()),
                (dimmer.clone(), "/capability/b".to_string()),
            ]
            .into(),
            capability_names: [
                (switch, "Schalter".to_string()),
                (dimmer, "Stehlampe".to_string()),
            ]
            .into(),
            ..Default::default()
        };
        assert_eq!(
            capability_renames("S1", &blueprint, &target),
            [("/capability/a".to_string(), "Deckenlicht".to_string())]
        );
    }
}
