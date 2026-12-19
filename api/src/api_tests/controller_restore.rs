use super::*;

const PLUG: &str = "3ab75667305a4db88fa62c3944fda20a";
const OFFICE: &str = "07a8d67ab1d74b5894d536f056b93cb4";

/// The plug as the controller reports it when it finds it again. The reference wants an object for
/// `volatile`; the recorded device has null, so it is left out (as in the write tests).
fn found_plug(original: &Value) -> Value {
    let mut found = original.clone();
    let object = found.as_object_mut().unwrap();
    object.remove("volatile");
    object.remove("location");
    found
}

fn plug(devices: &Value) -> Value {
    devices
        .as_array()
        .unwrap()
        .iter()
        .find(|device| device["id"] == PLUG)
        .cloned()
        .expect("the plug is in the fixture")
}

fn status_of(restore: &Value, serial: &str) -> String {
    restore["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|device| device["serial"] == serial)
        .unwrap_or_else(|| panic!("no device {serial} in {restore}"))["status"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A gateway whose controller lost the plug (and so looks like one that was rebuilt), after the
/// snapshot of the complete configuration was taken.
async fn gateway_that_lost_the_plug() -> (Gateway, Value) {
    let gateway = Gateway::start().await;
    gateway
        .eventually("/events/deliveries?status=done", |d| {
            d.as_array().is_some_and(|a| {
                a.iter().any(|e| {
                    e["handler"]
                        .as_str()
                        .is_some_and(|h| h.contains("snapshot"))
                })
            })
        })
        .await;
    let original = plug(&gateway.mock.devices());
    assert_ok(gateway.delete(&format!("/device/{PLUG}")).await);
    (gateway, original)
}

#[tokio::test]
async fn the_plan_lists_what_the_controller_lacks_and_changes_nothing() {
    let (gateway, original) = gateway_that_lost_the_plug().await;
    gateway.mock.clear_requests();

    let plan = assert_ok(gateway.get("/restore").await);
    let serial = original["serialNumber"].as_str().unwrap();
    assert_eq!(plan["running"], false);
    assert_eq!(status_of(&plan, serial), "waiting");
    assert_eq!(plan["open"], 1);
    // The controller, the virtual devices and the radiators it already has are not part of it.
    let writes: Vec<_> = gateway
        .mock
        .requests()
        .into_iter()
        .filter(|r| r.method != "GET")
        .collect();
    assert!(writes.is_empty(), "{writes:?}");
}

#[tokio::test]
async fn a_reset_device_gets_its_old_name_and_room_back_and_the_search_ends() {
    let (gateway, original) = gateway_that_lost_the_plug().await;
    let serial = original["serialNumber"].as_str().unwrap().to_owned();

    let started = assert_ok(gateway.post("/restore/start", json!({})).await);
    assert_eq!(started["running"], true);
    assert_eq!(
        gateway
            .mock
            .requests_to("POST", "/action")
            .iter()
            .filter(|r| format!("{:?}", r.body).contains("ActivateDeviceDiscovery"))
            .count(),
        1
    );

    // The controller finds the device again, under a new name and without a room.
    let mut found = found_plug(&original);
    found["config"]["name"] = json!("Neues Geraet");
    let mut devices = gateway.mock.devices();
    devices.as_array_mut().unwrap().push(found.clone());
    gateway.mock.set_devices(devices);
    gateway.mock.push_event(json!({
        "type": "DeviceFound",
        "namespace": "core.RWE",
        "source": "/device/00000000000000000000000000000000",
        "timestamp": "2026-12-19T10:00:00.000Z",
        "data": found,
    }));

    let restore = gateway
        .eventually("/restore", |r| {
            r["devices"]
                .as_array()
                .is_some_and(|d| d.iter().any(|d| d["status"] == "configured"))
        })
        .await;
    assert_eq!(status_of(&restore, &serial), "configured");
    let saved = plug(&gateway.mock.devices());
    assert_eq!(saved["config"]["name"], original["config"]["name"]);
    assert_eq!(saved["location"], format!("/location/{OFFICE}"));

    let stopped = assert_ok(gateway.post("/restore/stop", json!({})).await);
    assert_eq!(stopped["running"], false);
    assert_eq!(
        gateway
            .mock
            .requests_to("POST", "/action")
            .iter()
            .filter(|r| format!("{:?}", r.body).contains("DeactivateDeviceDiscovery"))
            .count(),
        1
    );
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_room_the_controller_lacks_is_made_once() {
    let (gateway, original) = gateway_that_lost_the_plug().await;
    // The room of the plug is gone as well; another device of that room is lost with it.
    assert_ok(gateway.delete(&format!("/location/{OFFICE}")).await);
    assert_ok(gateway.post("/restore/start", json!({})).await);

    let found = found_plug(&original);
    let mut devices = gateway.mock.devices();
    devices.as_array_mut().unwrap().push(found.clone());
    gateway.mock.set_devices(devices);
    gateway.mock.push_event(json!({
        "type": "DeviceFound", "namespace": "core.RWE", "source": "/device/x",
        "timestamp": "2026-12-19T10:00:00.000Z", "data": found,
    }));

    gateway
        .eventually("/restore", |r| {
            r["devices"]
                .as_array()
                .is_some_and(|d| d.iter().any(|d| d["status"] == "configured"))
        })
        .await;
    let rooms: Vec<_> = gateway
        .mock
        .locations()
        .into_iter()
        .filter(|room| room["config"]["name"] == "Büro ")
        .collect();
    assert_eq!(rooms.len(), 1, "{rooms:?}");
    assert_eq!(rooms[0]["config"]["type"], "Office");
    let saved = plug(&gateway.mock.devices());
    assert_eq!(
        saved["location"],
        format!("/location/{}", rooms[0]["id"].as_str().unwrap())
    );
}

#[tokio::test]
async fn a_second_start_and_a_start_with_nothing_to_restore_are_refused() {
    let gateway = Gateway::start().await;
    gateway
        .eventually("/events/deliveries?status=done", |d| {
            d.as_array().is_some_and(|a| {
                a.iter().any(|e| {
                    e["handler"]
                        .as_str()
                        .is_some_and(|h| h.contains("snapshot"))
                })
            })
        })
        .await;
    // Everything is on the controller.
    let (status, body) = gateway.post("/restore/start", json!({})).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (409, Some("NOTHING_TO_RESTORE"))
    );
    assert!(gateway.mock.requests_to("POST", "/action").is_empty());
    assert_eq!(gateway.post("/restore/stop", json!({})).await.0, 404);
}

#[tokio::test]
async fn a_scenario_the_controller_lacks_is_listed_and_one_with_a_dead_link_is_marked() {
    let gateway = Gateway::start().await;
    gateway
        .eventually("/events/deliveries?status=done", |d| {
            d.as_array().is_some_and(|a| {
                a.iter().any(|e| {
                    e["handler"]
                        .as_str()
                        .is_some_and(|h| h.contains("snapshot"))
                })
            })
        })
        .await;
    let scenario = gateway.mock.interactions().remove(0);
    let name = scenario["name"].as_str().unwrap().to_owned();
    let id = scenario["id"].as_str().unwrap();
    assert_ok(gateway.delete(&format!("/interaction/{id}")).await);
    gateway.mock.clear_requests();

    // Nothing to reset, but a scenario to bring back: the plan lists it and changes nothing.
    let plan = assert_ok(gateway.get("/restore").await);
    let listed: Vec<_> = plan["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["name"] == name.as_str())
        .collect();
    assert_eq!(listed.len(), 1, "{plan}");
    assert_eq!(listed[0]["status"], "waiting");
    assert!(gateway.mock.requests().iter().all(|r| r.method == "GET"));

    // The recorded scenario uses capabilities that the recorded configuration does not have, so
    // waiting for devices would never end: it says so instead.
    let started = assert_ok(gateway.post("/restore/start", json!({})).await);
    assert_eq!(started["running"], false);
    let entry = started["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name.as_str())
        .unwrap();
    assert_eq!(entry["status"], "failed");
    assert!(entry["reason"].as_str().unwrap().contains("/capability/"));
    assert!(gateway.mock.requests_to("POST", "/interaction").is_empty());
    assert!(gateway.mock.requests_to("POST", "/action").is_empty());
}

#[tokio::test]
async fn the_function_of_a_reset_device_gets_its_old_name_back() {
    let (gateway, original) = gateway_that_lost_the_plug().await;
    let capability_id = original["capabilities"][0]
        .as_str()
        .unwrap()
        .trim_start_matches("/capability/")
        .to_owned();
    let saved_name = |gateway: &Gateway| {
        gateway
            .mock
            .capabilities()
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == capability_id.as_str())
            .unwrap()["config"]["name"]
            .clone()
    };
    let old_name = saved_name(&gateway);

    // The reset controller gives the function its default name again. The recorded capabilities
    // lack the `class` that the reference requires on a write, so it is added (as in the write
    // tests for `volatile`).
    let mut capabilities = gateway.mock.capabilities();
    for capability in capabilities.as_array_mut().unwrap() {
        if capability["id"] == capability_id.as_str() {
            capability["class"] = json!("Actuator");
            capability["config"]["name"] = json!("Standardname");
        }
    }
    gateway.mock.set_capabilities(capabilities);
    assert_ok(gateway.post("/restore/start", json!({})).await);

    let found = found_plug(&original);
    let mut devices = gateway.mock.devices();
    devices.as_array_mut().unwrap().push(found.clone());
    gateway.mock.set_devices(devices);
    gateway.mock.push_event(json!({
        "type": "DeviceFound", "namespace": "core.RWE", "source": "/device/x",
        "timestamp": "2026-12-19T10:00:00.000Z", "data": found,
    }));

    gateway
        .eventually("/restore", |r| {
            r["devices"]
                .as_array()
                .is_some_and(|d| d.iter().any(|d| d["status"] == "configured"))
        })
        .await;
    assert_eq!(saved_name(&gateway), old_name);
    assert_eq!(
        gateway
            .mock
            .requests_to("PUT", &format!("/capability/{capability_id}"))
            .len(),
        1
    );
    gateway.mock.assert_clean();
}
