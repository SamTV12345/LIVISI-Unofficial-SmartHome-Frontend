use livisi_home::domain::capability::CapabilityStateResponse;
use livisi_home::domain::device::DeviceResponse;
use livisi_home::domain::home::Home;
use serde_json::{Value, json};

use super::*;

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
fn a_room_climate_control_is_a_thermostat_but_a_radiator_thermostat_is_not() {
    let home = home_with(
        json!([
            device("VRCC", "d1", "c1", "Living room"),
            device("RST", "d2", "c2", "Radiator")
        ]),
        json!([
            state("c1", "setpointTemperature", json!(21.5)),
            state("c2", "temperature", json!(20.0))
        ]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Thermostat {
            current: None,
            target: Some(21.5)
        }]
    );
    assert!(expose("d2", &home.devices["d2"]).is_none());
}

#[test]
fn a_contact_reports_open_and_unknown_kinds_are_left_out() {
    let home = home_with(
        json!([
            device("WDS", "d1", "c1", "Window"),
            device("WSD2", "d2", "c2", "Smoke")
        ]),
        json!([
            state("c1", "isOpen", json!(true)),
            state("c2", "isSmokeAlarm", json!(false))
        ]),
    );
    assert_eq!(
        expose("d1", &home.devices["d1"]).unwrap().abilities,
        vec![Ability::Contact { open: true }]
    );
    assert!(expose("d2", &home.devices["d2"]).is_none());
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
fn a_command_the_device_has_no_state_for_is_refused() {
    let home = home_with(
        json!([device("WDS", "d1", "c1", "Window")]),
        json!([state("c1", "isOpen", json!(false))]),
    );
    assert!(action_for(&home.devices["d1"], Command::SetSwitch(true)).is_err());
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
