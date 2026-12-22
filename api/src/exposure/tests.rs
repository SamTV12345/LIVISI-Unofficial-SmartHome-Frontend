use livisi_home::domain::capability::CapabilityStateResponse;
use livisi_home::domain::device::DeviceResponse;
use livisi_home::domain::home::Home;
use serde_json::{Value, json};

use super::*;

/// A device while nothing has moved.
fn expose(id: &str, device: &DeviceStore) -> Option<ExposedDevice> {
    super::expose(id, device, &Movements::default())
}

fn home_with(devices: Value, states: Value) -> Home {
    let mut home = Home::default();
    let devices: DeviceResponse = serde_json::from_value(devices).unwrap();
    let states: CapabilityStateResponse = serde_json::from_value(states).unwrap();
    home.set_devices(devices);
    home.set_capabilities_state(states);
    home
}

fn device(kind: &str, id: &str, capability: &str, name: &str) -> Value {
    json!({
        "manufacturer": "RWE", "type": kind, "version": "1", "product": "CosipDevices.RWE",
        "serialNumber": format!("serial-{id}"), "id": id, "location": "/location/l",
        "capabilities": [format!("/capability/{capability}")], "config": { "name": name }
    })
}

fn state(capability: &str, key: &str, value: Value) -> Value {
    json!({ "id": capability, "state": { key: { "value": value, "lastChanged": "2024-01-01T00:00:00Z" } } })
}

#[test]
fn a_plug_is_a_switch_with_its_state() {
    let home = home_with(
        json!([device("PSS", "d1", "c1", "Lamp")]),
        json!([state("c1", "onState", json!(true))]),
    );
    let exposed = expose("d1", &home.devices["d1"]).unwrap();
    assert_eq!(exposed.name, "Lamp");
    assert_eq!(exposed.abilities, vec![Ability::Switch { on: true }]);
    assert!(exposed.reachable);
}

#[test]
fn a_room_climate_control_is_a_thermostat() {
    let home = home_with(
        json!([device("VRCC", "d1", "c1", "Living room")]),
        json!([state("c1", "setpointTemperature", json!(21.5))]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Thermostat {
            current: None,
            target: Some(21.5)
        }]
    );
}

#[test]
fn a_radiator_thermostat_with_a_setpoint_is_a_thermostat_and_one_without_is_left_out() {
    let home = home_with(
        json!([
            device("RST", "d1", "c1", "Radiator"),
            device("RST", "d2", "c2", "Old radiator")
        ]),
        json!([
            json!({ "id": "c1", "state": {
                "pointTemperature": { "value": 21, "lastChanged": "2024-01-01T00:00:00Z" },
                "temperature": { "value": 23.3, "lastChanged": "2024-01-01T00:00:00Z" }
            } }),
            state("c2", "temperature", json!(20.0))
        ]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Thermostat {
            current: Some(23.3),
            target: Some(21.0)
        }]
    );
    assert!(expose("d2", &home.devices["d2"]).is_none());
}

#[test]
fn a_contact_reports_open_and_unknown_kinds_are_left_out() {
    let home = home_with(
        json!([
            device("WDS", "d1", "c1", "Window"),
            device("WSC2", "d2", "c2", "Remote")
        ]),
        json!([
            state("c1", "isOpen", json!(true)),
            state("c2", "index", json!(1))
        ]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Contact { open: true }]
    );
    assert!(expose("d2", &home.devices["d2"]).is_none());
}

#[test]
fn both_generations_of_smoke_detectors_tell_smoke_and_a_low_battery() {
    let mut home = home_with(
        json!([
            device("WSD", "d1", "c1", "Hall"),
            device("WSD2", "d2", "c2", "Kitchen")
        ]),
        json!([
            // The siren is a switch of the same device and not what is offered.
            json!({ "id": "c1", "state": {
                "onState": { "value": true, "lastChanged": "2024-01-01T00:00:00Z" },
                "isSmokeAlarm": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" }
            } }),
            state("c2", "isSmokeAlarm", json!(true))
        ]),
    );
    let own = json!({ "isBatteryLow": { "value": true, "lastChanged": "2024-01-01T00:00:00Z" } });
    home.devices.get_mut("d2").unwrap().state = serde_json::from_value(own).unwrap();
    let smoke = |alarm, battery_low| vec![Ability::Smoke { alarm, battery_low }];
    let abilities = |id: &str| expose(id, &home.devices[id]).unwrap().abilities;
    assert_eq!(abilities("d1"), smoke(false, false));
    assert_eq!(abilities("d2"), smoke(true, true));
}

#[test]
fn both_motion_detectors_are_quiet_whatever_they_counted_before_the_gateway_started() {
    let home = home_with(
        json!([
            device("WMD", "d1", "c1", "Hall"),
            device("WMDO", "d2", "c2", "Garden")
        ]),
        json!([
            state("c1", "motionDetectedCount", json!(7)),
            state("c2", "motionDetectedCount", json!(0))
        ]),
    );
    for id in ["d1", "d2"] {
        assert_eq!(
            expose(id, &home.devices[id]).unwrap().abilities,
            vec![Ability::Motion { detected: false }]
        );
    }
}

#[test]
fn a_device_without_a_known_state_is_not_offered() {
    let home = home_with(json!([device("PSS", "d1", "c1", "Lamp")]), json!([]));
    assert!(expose("d1", &home.devices["d1"]).is_none());
}

#[test]
fn switching_becomes_the_set_state_action_the_web_ui_sends() {
    let home = home_with(
        json!([device("PSS", "d1", "c1", "Lamp")]),
        json!([state("c1", "onState", json!(false))]),
    );
    let action = action_for(&home.devices["d1"], Command::SetSwitch(true)).unwrap();
    assert_eq!(
        serde_json::to_value(&action).unwrap(),
        json!({
            "type": "SetState", "id": "c1", "namespace": "CosipDevices.RWE",
            "target": "/capability/c1",
            "params": { "onState": { "type": "Constant", "value": true } }
        })
    );
}

#[test]
fn a_target_temperature_goes_to_the_setpoint_capability_in_the_core_namespace() {
    let home = home_with(
        json!([device("VRCC", "d1", "c1", "Living room")]),
        json!([state("c1", "setpointTemperature", json!(20.0))]),
    );
    let action = action_for(&home.devices["d1"], Command::SetTarget(22.5)).unwrap();
    assert_eq!(action.namespace, "core.RWE");
    assert_eq!(action.target, "/capability/c1");
    assert_eq!(
        serde_json::to_value(&action).unwrap()["params"],
        json!({ "setpointTemperature": { "type": "Constant", "value": 22.5 } })
    );
}

#[test]
fn a_radiator_thermostat_gets_its_target_in_point_temperature() {
    let home = home_with(
        json!([device("RST", "d1", "c1", "Radiator")]),
        json!([state("c1", "pointTemperature", json!(21))]),
    );
    let action = action_for(&home.devices["d1"], Command::SetTarget(22.0)).unwrap();
    assert_eq!(action.namespace, "core.RWE");
    assert_eq!(action.target, "/capability/c1");
    assert_eq!(
        serde_json::to_value(&action).unwrap()["params"],
        json!({ "pointTemperature": { "type": "Constant", "value": 22.0 } })
    );
}

#[test]
fn a_command_the_device_has_no_state_for_is_refused() {
    let home = home_with(
        json!([device("WDS", "d1", "c1", "Window")]),
        json!([state("c1", "isOpen", json!(false))]),
    );
    assert!(action_for(&home.devices["d1"], Command::SetSwitch(true)).is_err());
}

fn hue(kind: &str) -> Value {
    json!({
        "manufacturer": "Philips", "type": kind, "version": "1", "product": "Hue.Philips",
        "serialNumber": "serial-h", "id": "h1", "location": "/location/l",
        "capabilities": ["/capability/c1"], "config": { "name": "Sofa" }
    })
}

#[test]
fn a_dimmer_is_a_light_with_its_brightness() {
    let home = home_with(
        json!([device("ISD2", "d1", "c1", "Ceiling")]),
        json!([state("c1", "dimLevel", json!(40))]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Light {
            on: true,
            brightness: Some(40)
        }]
    );
    let off = home_with(
        json!([device("ISD2", "d1", "c1", "Ceiling")]),
        json!([state("c1", "dimLevel", json!(0))]),
    );
    assert_eq!(
        expose("d1", &off.devices["d1"]).unwrap().abilities,
        vec![Ability::Light {
            on: false,
            brightness: Some(0)
        }]
    );
}

#[test]
fn a_hue_light_is_on_by_its_switch_or_else_by_its_brightness() {
    let switched = home_with(
        json!([hue("DimmableLight")]),
        json!([json!({ "id": "c1", "state": {
            "onOff": { "value": true, "lastChanged": "2024-01-01T00:00:00Z" },
            "brightness": { "value": 30, "lastChanged": "2024-01-01T00:00:00Z" } } })]),
    );
    assert_eq!(
        expose("h1", &switched.devices["h1"]).unwrap().abilities,
        vec![Ability::Light {
            on: true,
            brightness: Some(30)
        }]
    );
    let plain = home_with(
        json!([hue("DimmableLight")]),
        json!([state("c1", "brightness", json!(0))]),
    );
    assert_eq!(
        expose("h1", &plain.devices["h1"]).unwrap().abilities,
        vec![Ability::Light {
            on: false,
            brightness: Some(0)
        }]
    );
    let on_off_only = home_with(
        json!([hue("OnOffLight")]),
        json!([state("c1", "onOff", json!(true))]),
    );
    assert_eq!(
        expose("h1", &on_off_only.devices["h1"]).unwrap().abilities,
        vec![Ability::Light {
            on: true,
            brightness: None
        }]
    );
}

#[test]
fn a_luminaire_and_a_light_without_state_are_not_offered() {
    let luminaire = home_with(
        json!([hue("Luminaire")]),
        json!([state("c1", "brightness", json!(30))]),
    );
    assert!(expose("h1", &luminaire.devices["h1"]).is_none());
    let silent = home_with(json!([hue("DimmableLight")]), json!([]));
    assert!(expose("h1", &silent.devices["h1"]).is_none());
}

#[test]
fn a_dimmer_is_set_through_its_dim_level_in_its_own_namespace() {
    let home = home_with(
        json!([device("ISD2", "d1", "c1", "Ceiling")]),
        json!([state("c1", "dimLevel", json!(40))]),
    );
    let device = &home.devices["d1"];
    let action = action_for(device, Command::SetBrightness(65)).unwrap();
    assert_eq!(action.namespace, "CosipDevices.RWE");
    assert_eq!(
        serde_json::to_value(&action).unwrap()["params"],
        json!({ "dimLevel": { "type": "Constant", "value": 65 } })
    );
    // Off and on are the ends of the dim level, as in the web UI.
    let off = action_for(device, Command::SetLight(false)).unwrap();
    assert_eq!(
        serde_json::to_value(&off).unwrap()["params"],
        json!({ "dimLevel": { "type": "Constant", "value": 0 } })
    );
    let on = action_for(device, Command::SetLight(true)).unwrap();
    assert_eq!(
        serde_json::to_value(&on).unwrap()["params"],
        json!({ "dimLevel": { "type": "Constant", "value": 100 } })
    );
}

#[test]
fn a_hue_light_is_switched_by_on_off_when_it_has_one_and_dimmed_by_brightness() {
    let both = home_with(
        json!([hue("DimmableLight")]),
        json!([json!({ "id": "c1", "state": {
            "onOff": { "value": false, "lastChanged": "2024-01-01T00:00:00Z" },
            "brightness": { "value": 30, "lastChanged": "2024-01-01T00:00:00Z" } } })]),
    );
    let device = &both.devices["h1"];
    let on = action_for(device, Command::SetLight(true)).unwrap();
    assert_eq!(on.namespace, "core.RWE");
    assert_eq!(
        serde_json::to_value(&on).unwrap()["params"],
        json!({ "onOff": { "type": "Constant", "value": true } })
    );
    let dim = action_for(device, Command::SetBrightness(20)).unwrap();
    assert_eq!(
        serde_json::to_value(&dim).unwrap()["params"],
        json!({ "brightness": { "type": "Constant", "value": 20 } })
    );
    // Without an on/off state of its own, the brightness stands for it.
    let plain = home_with(
        json!([hue("DimmableLight")]),
        json!([state("c1", "brightness", json!(30))]),
    );
    let off = action_for(&plain.devices["h1"], Command::SetLight(false)).unwrap();
    assert_eq!(
        serde_json::to_value(&off).unwrap()["params"],
        json!({ "brightness": { "type": "Constant", "value": 0 } })
    );
}

#[tokio::test]
async fn a_listener_that_falls_behind_is_told_to_read_everything_again() {
    let bus = ChangeBus::new();
    let mut stream = bus.subscribe();
    let id = DeviceId::from("d1");
    for _ in 0..300 {
        bus.publish(StateChange::Removed(id.clone()));
    }
    assert_eq!(stream.next().await, Some(StateChange::Resync));
}

#[tokio::test]
async fn a_change_reaches_a_listener_and_nobody_listening_is_no_problem() {
    let bus = ChangeBus::new();
    bus.publish(StateChange::Resync);
    let mut stream = bus.subscribe();
    bus.publish(StateChange::Removed(DeviceId::from("d1")));
    assert_eq!(
        stream.next().await,
        Some(StateChange::Removed(DeviceId::from("d1")))
    );
}
