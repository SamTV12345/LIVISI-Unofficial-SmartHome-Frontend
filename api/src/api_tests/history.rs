use chrono::{Duration, Utc};

use super::*;

/// The temperature of a radiator thermostat of the mock.
const TEMPERATURE: &str = "6a605c933cb644f79a41a072340e3573";
const CONTACT: &str = "b7e24d9a61c34c0f9a58d3f07c12e846";

fn history(capability: &str, property: &str, start: &str, end: &str) -> String {
    format!("/history?capability={capability}&property={property}&start={start}&end={end}")
}

fn the_last_hour(capability: &str, property: &str) -> String {
    let text = |hours| {
        (Utc::now() + Duration::hours(hours))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string()
    };
    history(capability, property, &text(-1), &text(1))
}

fn values(points: &Value) -> Vec<f64> {
    let points = points.as_array().unwrap();
    points
        .iter()
        .map(|point| point["value"].as_f64().unwrap())
        .collect()
}

fn state_changed(capability: &str, minutes_ago: i64, properties: Value) -> Value {
    json!({
        "type": "StateChanged",
        "namespace": "core.RWE",
        "desc": "/desc",
        "source": format!("/capability/{capability}"),
        "timestamp": (Utc::now() - Duration::minutes(minutes_ago)).to_rfc3339(),
        "properties": properties,
    })
}

#[tokio::test]
async fn a_change_is_kept_and_survives_a_restart_without_the_controller() {
    let gateway = Gateway::start().await;
    gateway.wait_for_socket().await;
    gateway
        .mock
        .push_event(state_changed(TEMPERATURE, 30, json!({"temperature": 19.5})));
    gateway
        .mock
        .push_event(state_changed(TEMPERATURE, 20, json!({"temperature": 20.5})));
    gateway
        .mock
        .push_event(state_changed(CONTACT, 10, json!({"isOpen": true})));

    let kept = |points: &Value| {
        let mut values = values(points);
        // A refresh writes down once more what still holds.
        values.dedup();
        values.ends_with(&[19.5, 20.5])
    };
    gateway
        .eventually(&the_last_hour(TEMPERATURE, "temperature"), kept)
        .await;
    gateway
        .eventually(&the_last_hour(CONTACT, "isOpen"), |points| {
            values(points).ends_with(&[1.0])
        })
        .await;

    let (mock, schema) = gateway.stop().await;
    let again = Gateway::start_with(Options {
        mock: Some(mock),
        schema: Some(schema),
        ..Options::default()
    })
    .await;
    let points = assert_ok(again.get(&the_last_hour(TEMPERATURE, "temperature")).await);
    assert!(kept(&points), "{points}");
}

#[tokio::test]
async fn at_the_start_the_controllers_own_records_are_taken_over() {
    let gateway = Gateway::start().await;
    // The mock has one record of everything, from July 2024.
    let recorded = history(
        TEMPERATURE,
        "temperature",
        "2024-07-30T02:30:00Z",
        "2024-07-30T02:40:00Z",
    );
    let points = gateway
        .eventually(&recorded, |points| values(points).contains(&21.5))
        .await;
    // Before it, there is what held since the last change the controller knows of.
    assert_eq!(values(&points), [26.7, 21.5, 21.5]);
    let asked = gateway.mock.requests_to("GET", "/data/capability");
    assert!(!asked.is_empty());
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn an_unknown_capability_or_a_wrong_time_is_refused() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.status_of(&the_last_hour("nothing", "x")).await, 404);
    let wrong = history(TEMPERATURE, "temperature", "yesterday", "today");
    assert_eq!(gateway.status_of(&wrong).await, 400);
}

#[tokio::test]
async fn the_heating_report_knows_the_rooms_and_heating_with_an_open_window() {
    let gateway = Gateway::start().await;
    gateway.wait_for_socket().await;
    let report = assert_ok(gateway.get("/heating-report").await);
    let room = report
        .as_array()
        .unwrap()
        .iter()
        .find(|room| room["hasWindows"] == true)
        .expect("a room with a window")
        .clone();
    assert_eq!(room["minutesPerDegree"], Value::Null);

    let home = assert_ok(gateway.get("/api/all").await);
    let climate = home["devices"]
        .as_object()
        .unwrap()
        .values()
        .find(|device| device["type"] == "VRCC" && device["locationData"]["id"] == room["location"])
        .unwrap();
    let capability = |property: &str| {
        let states = climate["capabilityState"].as_array().unwrap();
        let state = states
            .iter()
            .find(|state| state["state"].get(property).is_some());
        state.unwrap()["id"].as_str().unwrap().to_owned()
    };
    for (id, minutes, properties) in [
        (capability("temperature"), 100, json!({"temperature": 18})),
        (
            capability("setpointTemperature"),
            100,
            json!({"setpointTemperature": 21}),
        ),
        (CONTACT.to_owned(), 70, json!({"isOpen": true})),
        (CONTACT.to_owned(), 40, json!({"isOpen": false})),
    ] {
        gateway
            .mock
            .push_event(state_changed(&id, minutes, properties));
    }
    gateway
        .eventually("/heating-report", |report| {
            let rooms = report.as_array().unwrap();
            let found = rooms.iter().find(|r| r["location"] == room["location"]);
            // Half an hour without the ten minutes for airing.
            found.is_some_and(|room| room["windowMinutes"] == 20 && room["windowTimes"] == 1)
        })
        .await;
    assert_eq!(gateway.status_of("/heating-report?days=0").await, 400);
}
