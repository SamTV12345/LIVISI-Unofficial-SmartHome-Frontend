//! What the gateway says and understands over MQTT. Each device has its state as one JSON object
//! under `livisi/<id>/state`; the announcements tell Home Assistant which entity reads what of it.

use livisi_exposure::domain::{Ability, Command, DeviceId, ExposedDevice, TARGET_MAX, TARGET_MIN};
use serde_json::{Map, Value, json};

/// Whether the gateway itself is there.
pub const STATUS: &str = "livisi/status";
pub const ONLINE: &str = "online";
pub const OFFLINE: &str = "offline";
/// Home Assistant says here when it has started.
pub const HOME_ASSISTANT_STATUS: &str = "homeassistant/status";
pub const COMMANDS: &str = "livisi/+/+/set";

/// A message the broker keeps for whoever comes later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub topic: String,
    pub payload: String,
}

impl Message {
    fn new(topic: String, payload: impl Into<String>) -> Self {
        Self {
            topic,
            payload: payload.into(),
        }
    }
}

fn topic(id: &str, what: &str) -> String {
    format!("livisi/{id}/{what}")
}

/// The device's state and whether it answers.
pub fn state(device: &ExposedDevice) -> Vec<Message> {
    let on_off = |on: bool| if on { "ON" } else { "OFF" };
    let mut values = Map::new();
    let mut put = |name: &str, value: Value| values.insert(name.to_owned(), value);
    for ability in &device.abilities {
        match ability {
            Ability::Switch { on } => {
                put("switch", on_off(*on).into());
            }
            Ability::Light { on, brightness } => {
                put("light", on_off(*on).into());
                if let Some(percent) = brightness {
                    put("brightness", (*percent).into());
                }
            }
            Ability::Contact { open } => {
                put("open", on_off(*open).into());
            }
            Ability::Smoke { alarm, battery_low } => {
                put("smoke", on_off(*alarm).into());
                put("battery_low", on_off(*battery_low).into());
            }
            Ability::Motion { detected } => {
                put("motion", on_off(*detected).into());
            }
            Ability::Thermostat { current, target } => {
                put("temperature", degrees(*current));
                put("target", degrees(*target));
            }
            Ability::Humidity { percent } => {
                put("humidity", json!(rounded(*percent)));
            }
        }
    }
    let id = &device.id.0;
    let there = if device.reachable { ONLINE } else { OFFLINE };
    vec![
        Message::new(topic(id, "state"), Value::Object(values).to_string()),
        Message::new(topic(id, "availability"), there),
    ]
}

/// An f32 of 21.2 would be 21.200000762939453 in JSON.
fn rounded(value: f32) -> f64 {
    (f64::from(value) * 10.0).round() / 10.0
}

fn degrees(value: Option<f32>) -> Value {
    value.map_or(Value::Null, |value| json!(rounded(value)))
}

/// One entity of a device for Home Assistant.
struct Entity {
    /// Home Assistant's kind of entity, e.g. `binary_sensor`.
    component: &'static str,
    /// Unique within the device.
    name: &'static str,
    config: Value,
}

fn template(value: &str) -> String {
    format!("{{{{ value_json.{value} }}}}")
}

fn binary(name: &'static str, class: &str) -> Entity {
    Entity {
        component: "binary_sensor",
        name,
        config: json!({"device_class": class, "value_template": template(name)}),
    }
}

fn sensor(name: &'static str, unit: &str) -> Entity {
    Entity {
        component: "sensor",
        name,
        config: json!({
            "device_class": name, "state_class": "measurement",
            "unit_of_measurement": unit, "value_template": template(name),
        }),
    }
}

fn entities(id: &str, ability: &Ability) -> Vec<Entity> {
    let command = |what: &str| topic(id, &format!("{what}/set"));
    let state = topic(id, "state");
    match ability {
        Ability::Switch { .. } => vec![Entity {
            component: "switch",
            name: "switch",
            config: json!({"name": null, "command_topic": command("switch"), "value_template": template("switch")}),
        }],
        Ability::Light { brightness, .. } => {
            let mut config = json!({"name": null, "command_topic": command("light"), "state_value_template": template("light")});
            if brightness.is_some() {
                config["brightness_scale"] = 100.into();
                config["brightness_command_topic"] = command("brightness").into();
                config["brightness_state_topic"] = state.into();
                config["brightness_value_template"] = template("brightness").into();
            }
            vec![Entity {
                component: "light",
                name: "light",
                config,
            }]
        }
        Ability::Contact { .. } => vec![binary("open", "opening")],
        Ability::Smoke { .. } => vec![binary("smoke", "smoke"), binary("battery_low", "battery")],
        Ability::Motion { .. } => vec![binary("motion", "motion")],
        // The controller decides when it heats, so heating is the only mode there is.
        Ability::Thermostat { .. } => vec![
            Entity {
                component: "climate",
                name: "climate",
                config: json!({
                    "name": null, "modes": ["heat"], "temperature_unit": "C",
                    "min_temp": TARGET_MIN, "max_temp": TARGET_MAX, "temp_step": 0.5,
                    "mode_state_topic": state, "mode_state_template": "heat",
                    "current_temperature_topic": state, "current_temperature_template": template("temperature"),
                    "temperature_state_topic": state, "temperature_state_template": template("target"),
                    "temperature_command_topic": command("target"),
                }),
            },
            sensor("temperature", "°C"),
        ],
        Ability::Humidity { .. } => vec![sensor("humidity", "%")],
    }
}

/// Tells Home Assistant which entities the device has.
pub fn announcements(device: &ExposedDevice) -> Vec<Message> {
    let id = &device.id.0;
    let about = json!({
        "identifiers": [format!("livisi_{id}")],
        "name": device.friendly_name(),
        "manufacturer": "LIVISI",
        "suggested_area": device.room,
    });
    let availability = json!([{"topic": STATUS}, {"topic": topic(id, "availability")}]);
    let entities = device
        .abilities
        .iter()
        .flat_map(|ability| entities(id, ability));
    entities
        .map(
            |Entity {
                 component,
                 name,
                 mut config,
             }| {
                config["unique_id"] = format!("livisi_{id}_{name}").into();
                config["device"] = about.clone();
                config["origin"] = json!({"name": "LIVISI Unofficial Gateway"});
                config["availability"] = availability.clone();
                config["availability_mode"] = "all".into();
                // A thermostat names the topic for each of its values.
                if component != "climate" {
                    config["state_topic"] = topic(id, "state").into();
                }
                Message::new(
                    format!("homeassistant/{component}/livisi_{id}/{name}/config"),
                    config.to_string(),
                )
            },
        )
        .collect()
}

/// A command that came in, e.g. `ON` under `livisi/<id>/switch/set`.
pub fn command(topic: &str, payload: &str) -> Result<(DeviceId, Command), String> {
    let mut parts = topic.split('/');
    let (Some("livisi"), Some(id), Some(what), Some("set"), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err(format!("{topic} is no command"));
    };
    let payload = payload.trim();
    let wrong = || format!("{payload:?} is nothing to set {what} to");
    let on = || match payload.to_ascii_uppercase().as_str() {
        "ON" => Ok(true),
        "OFF" => Ok(false),
        _ => Err(wrong()),
    };
    let number = || payload.parse::<f32>().map_err(|_| wrong());
    let command = match what {
        "switch" => Command::SetSwitch(on()?),
        "light" => Command::SetLight(on()?),
        "target" => Command::set_target(number()?).map_err(|_| wrong())?,
        "brightness" => {
            let percent = number()?;
            if !(0.0..=100.0).contains(&percent) {
                return Err(wrong());
            }
            Command::SetBrightness(percent.round() as u8)
        }
        _ => return Err(format!("{what} cannot be set")),
    };
    Ok((DeviceId(id.to_owned()), command))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(abilities: Vec<Ability>) -> ExposedDevice {
        ExposedDevice {
            id: "d1".into(),
            name: "Raumklima".into(),
            room: Some("Bad".into()),
            abilities,
            reachable: true,
        }
    }

    fn json_of(messages: &[Message], topic: &str) -> Value {
        let found = messages.iter().find(|message| message.topic == topic);
        let message = found.unwrap_or_else(|| panic!("no {topic} in {messages:?}"));
        serde_json::from_str(&message.payload).unwrap()
    }

    #[test]
    fn a_room_climate_becomes_a_thermostat_with_sensors() {
        let climate = device(vec![
            Ability::Thermostat {
                current: Some(20.8),
                target: None,
            },
            Ability::Humidity { percent: 48.3 },
        ]);
        let announced = announcements(&climate);
        let topics: Vec<&str> = announced.iter().map(|m| m.topic.as_str()).collect();
        assert_eq!(
            topics,
            [
                "homeassistant/climate/livisi_d1/climate/config",
                "homeassistant/sensor/livisi_d1/temperature/config",
                "homeassistant/sensor/livisi_d1/humidity/config",
            ]
        );
        let config = json_of(&announced, topics[0]);
        assert_eq!(config["temperature_command_topic"], "livisi/d1/target/set");
        assert_eq!(config["device"]["name"], "Raumklima (Bad)");
        assert_eq!(config["device"]["suggested_area"], "Bad");

        let state = state(&climate);
        assert_eq!(
            json_of(&state, "livisi/d1/state"),
            json!({"temperature": 20.8, "target": null, "humidity": 48.3})
        );
        assert_eq!(
            state[1],
            Message::new("livisi/d1/availability".into(), ONLINE)
        );
    }

    #[test]
    fn only_a_dimmable_light_has_a_brightness() {
        let announced = |brightness| {
            let light = device(vec![Ability::Light {
                on: true,
                brightness,
            }]);
            let topic = "homeassistant/light/livisi_d1/light/config";
            json_of(&announcements(&light), topic)
        };
        assert_eq!(
            announced(Some(40))["brightness_command_topic"],
            "livisi/d1/brightness/set"
        );
        assert!(announced(None).get("brightness_command_topic").is_none());
    }

    #[test]
    fn commands_are_read_and_nonsense_is_refused() {
        let read = |what: &str, payload: &str| {
            command(&format!("livisi/d1/{what}/set"), payload).map(|(id, command)| {
                assert_eq!(id, "d1".into());
                command
            })
        };
        assert_eq!(read("switch", "ON"), Ok(Command::SetSwitch(true)));
        assert_eq!(read("light", "off"), Ok(Command::SetLight(false)));
        assert_eq!(read("target", "21.3"), Ok(Command::SetTarget(21.5)));
        assert_eq!(read("brightness", "40"), Ok(Command::SetBrightness(40)));
        for (what, payload) in [
            ("switch", "maybe"),
            ("target", "99"),
            ("target", "NaN"),
            ("brightness", "101"),
            ("state", "ON"),
        ] {
            assert!(read(what, payload).is_err(), "{what} {payload}");
        }
        assert!(command("livisi/d1/set", "ON").is_err());
    }
}
