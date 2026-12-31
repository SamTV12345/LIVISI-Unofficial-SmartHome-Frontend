use super::*;

#[tokio::test]
async fn read_routes_that_proxy_the_shc_answer_with_its_data() {
    let gateway = Gateway::start().await;

    let status = assert_ok(gateway.get("/status").await);
    assert_eq!(status["serialNumber"], "40156259078520000969");
    assert_eq!(status["controllerType"], "Avatar");

    let users = assert_ok(gateway.get("/users").await);
    assert_eq!(users["accountName"], "admin");

    let hash = assert_ok(gateway.get("/product/hash").await);
    assert_eq!(hash["hash"], "9f8c1b6d0a4e");

    let products = assert_ok(gateway.get("/product").await);
    assert!(products.is_object());

    let device_states = assert_ok(gateway.get("/device/states").await);
    assert!(!device_states.as_array().unwrap().is_empty());

    let capability_states = assert_ok(gateway.get("/capability/states").await);
    assert_eq!(capability_states.as_array().unwrap().len(), 39);

    let messages = assert_ok(gateway.get("/message").await);
    assert_eq!(messages.as_array().unwrap().len(), 6);
    let first = messages[0]["id"].as_str().unwrap();
    let one = assert_ok(gateway.get(&format!("/message/{first}")).await);
    assert_eq!(one["id"], first);

    let locations = assert_ok(gateway.get("/location").await);
    let location_id = locations[0]["id"].as_str().unwrap();
    let location = assert_ok(gateway.get(&format!("/location/{location_id}")).await);
    assert_eq!(location["id"], location_id);

    let interactions = assert_ok(gateway.get("/interaction").await);
    assert_eq!(interactions.as_array().unwrap().len(), 1);
    let interaction_id = interactions[0]["id"].as_str().unwrap();
    let interaction = assert_ok(gateway.get(&format!("/interaction/{interaction_id}")).await);
    assert_eq!(interaction["id"], interaction_id);

    let relationship = assert_ok(gateway.get("/relationship").await);
    assert_eq!(relationship.as_array().unwrap().len(), 1);

    let home = assert_ok(gateway.get("/home/setup").await);
    assert_eq!(home["config"]["postCode"], "66359");

    let usb = assert_ok(gateway.get("/usb_storage").await);
    assert_eq!(usb["external_storage"], false);

    let email = assert_ok(gateway.get("/email/settings").await);
    assert!(email.get("server_address").is_some(), "{email}");
    let test = assert_ok(gateway.get("/email/test").await);
    assert!(test.is_object() || test.is_string(), "{test}");

    let history = assert_ok(
        gateway
            .get("/data/capability?id=abc&startDate=2024-07-30")
            .await,
    );
    assert_eq!(history.as_array().unwrap().len(), 1);

    gateway.mock.assert_clean();
}

#[tokio::test]
async fn the_history_route_only_answers_on_its_own_path() {
    let gateway = Gateway::start().await;
    // The route is `/data/capability`; anything below is not routed at all.
    assert_eq!(gateway.status_of("/data/capability/other").await, 404);
}

#[tokio::test]
async fn locations_are_sorted_for_the_ui() {
    let gateway = Gateway::start().await;
    let locations = assert_ok(gateway.get("/location").await);
    let names: Vec<String> = locations
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["config"]["name"].as_str().unwrap_or("").to_lowercase())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "locations are listed by name");
}

#[tokio::test]
async fn sun_times_are_computed_from_the_homes_geo_location() {
    let gateway = Gateway::start().await;
    let sun = assert_ok(gateway.get("/service/sun-times").await);
    assert_eq!(sun["latitude"], 49.2);
    assert_eq!(sun["longitude"], 6.7);
    assert!(sun["sunrise"].is_string());
    assert!(sun["nextEventName"] == "sunrise" || sun["nextEventName"] == "sunset");
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn sun_times_reject_a_geo_location_that_cannot_be_read() {
    let gateway = Gateway::start().await;
    let mut setup = serde_json::from_str::<Value>(include_str!(
        "../../crates/livisi-shc-mock/fixtures/home_setup.json"
    ))
    .unwrap();
    setup["config"]["geoLocation"] = json!("nowhere");
    gateway.mock.fail("GET", "/home/setup", 200, setup, None);
    let (status, body) = gateway.get("/service/sun-times").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["geoLocation"], "nowhere");
}

#[tokio::test]
async fn sun_times_of_a_reset_controller_without_a_location_are_a_clear_400_not_a_decode_error() {
    let gateway = Gateway::start().await;
    let setup = json!({"id": "x", "config": {"country": null, "geoLocation": "", "householdType": null,
        "livingArea": null, "name": null, "numberOfFloors": null, "numberOfPersons": null, "postCode": null}});
    gateway.mock.fail("GET", "/home/setup", 200, setup, None);
    let (status, body) = gateway.get("/service/sun-times").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"], "Invalid geoLocation in home setup");
}

#[tokio::test]
async fn sun_times_accept_longitude_before_latitude() {
    let gateway = Gateway::start().await;
    let mut setup = serde_json::from_str::<Value>(include_str!(
        "../../crates/livisi-shc-mock/fixtures/home_setup.json"
    ))
    .unwrap();
    setup["config"]["geoLocation"] = json!("lat 6.7 / lon 49.2");
    gateway.mock.fail("GET", "/home/setup", 200, setup, None);
    let sun = assert_ok(gateway.get("/service/sun-times").await);
    // 6.7 is a valid latitude and 49.2 a valid longitude, so no swap happens.
    assert_eq!(sun["latitude"], 6.7);
    assert_eq!(sun["longitude"], 49.2);
}

#[tokio::test]
async fn the_openapi_document_lists_the_routes() {
    let gateway = Gateway::start().await;
    let doc = assert_ok(gateway.get("/api-docs/openapi.json").await);
    let paths = doc["paths"].as_object().expect("paths");
    for path in [
        "/status",
        "/action",
        "/location",
        "/events/stats",
        "/events/deliveries",
        "/events/unrecognized",
        "/data/capability",
        "/receiver",
        "/device-keys",
        "/device-keys/export",
    ] {
        assert!(
            paths.contains_key(path),
            "{path} missing from the OpenAPI document"
        );
    }
}

#[tokio::test]
async fn the_pictures_of_a_camera_are_listed_shown_and_deleted() {
    let gateway = Gateway::start().await;
    let none = assert_ok(gateway.get("/image?camera=abc").await);
    assert_eq!(none, serde_json::json!([]));

    let snapshot = serde_json::json!({
        "id": "00000000000000000000000000000001", "type": "TakeSnapshot",
        "namespace": "Camera.Samsung", "target": "/capability/abc", "params": {}
    });
    assert_ok(gateway.post("/action", snapshot).await);

    let images = assert_ok(gateway.get("/image?camera=abc&page=1").await);
    let id = images[0]["id"].as_str().unwrap();
    assert!(
        images[0]["data"]
            .as_str()
            .unwrap()
            .starts_with("data:image/jpeg;base64,/9j/")
    );
    // An empty description is none.
    assert_eq!(images[0]["description"], serde_json::Value::Null);

    let image = assert_ok(gateway.get(&format!("/image/{id}")).await);
    assert_eq!(image["id"], id);

    let (status, _) = gateway.delete(&format!("/image/{id}")).await;
    assert_eq!(status, 204);
    assert_eq!(
        assert_ok(gateway.get("/image?camera=abc").await),
        serde_json::json!([])
    );
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn an_id_of_a_picture_cannot_lead_anywhere_else() {
    let gateway = Gateway::start().await;
    for path in [
        "/image/..%2F..%2Fdevice",
        "/image/a%3Fb",
        "/image?camera=a%26size%3Dlarge",
    ] {
        assert_eq!(gateway.status_of(path).await, 400, "{path}");
    }
}

#[tokio::test]
async fn the_energy_of_a_meter_outlives_the_records_of_the_controller() {
    let mock = MockShc::start().await;
    let mut devices = mock.devices();
    devices[0]["type"] = json!("SmartMeter");
    let (meter, id) = (devices[0]["serialNumber"].clone(), devices[0]["id"].clone());
    let mut capabilities = mock.capabilities();
    let all = capabilities.as_array_mut().unwrap().iter_mut();
    let of_the_meter = format!("/device/{}", id.as_str().unwrap());
    for capability in all.filter(|c| c["device"] == of_the_meter.as_str()) {
        capability["type"] = json!("EnergyConsumptionSensor");
    }
    mock.set_devices(devices);
    mock.set_capabilities(capabilities);
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    // The gateway asks by itself, so nobody has to have looked at the page before.
    let path = "/data/utility/energy/supply";
    for _ in 0..100 {
        if gateway.mock.requests_to("GET", path).len() >= 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    gateway.mock.fail("GET", path, 404, json!({}), None);
    let asked = format!(
        "/energy-history?kind=energy&flow=supply&step=day&meter={}&start=2026-12-01T00:00:00Z&end=2026-12-31T00:00:00Z",
        meter.as_str().unwrap()
    );
    let days = gateway
        .eventually(&asked, |days| days.as_array().is_some_and(|d| d.len() == 3))
        .await;
    assert_eq!(
        days[0],
        json!({"time": "2026-12-22T23:00:00Z", "value": 5.0, "cost": 1.35})
    );
    let unknown = asked.replace("supply", "feedin");
    gateway
        .mock
        .fail("GET", "/data/utility/energy/feedin", 404, json!({}), None);
    assert_ne!(gateway.status_of(&unknown).await, 200);
}

#[tokio::test]
async fn the_energy_history_takes_only_what_the_controller_can_answer() {
    let gateway = Gateway::start().await;
    let time = "meter=m1&start=2026-12-01T00:00:00Z&end=2026-12-31T00:00:00Z";
    let power = assert_ok(
        gateway
            .get(&format!("/energy-history?kind=power&flow=twoway&{time}"))
            .await,
    );
    assert_eq!(
        power[2],
        serde_json::json!({"time": "2026-12-24T23:00:00Z", "value": 2400.0, "cost": null})
    );
    assert_ok(
        gateway
            .get(&format!("/energy-history?kind=storage&{time}"))
            .await,
    );
    for wrong in [
        "kind=energy&flow=supply",
        "kind=power",
        "kind=storage&flow=supply",
        "kind=water",
        "kind=power&flow=..",
    ] {
        let path = format!("/energy-history?{wrong}&{time}");
        assert_eq!(gateway.status_of(&path).await, 400, "{wrong}");
    }
    let no_time = "/energy-history?kind=storage&meter=m&start=today&end=tomorrow";
    assert_eq!(gateway.status_of(no_time).await, 400);
    gateway.mock.assert_clean();
}
