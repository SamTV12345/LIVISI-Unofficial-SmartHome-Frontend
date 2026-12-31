use super::*;

const PLUG: &str = "3ab75667305a4db88fa62c3944fda20a";
const RADIATOR: &str = "ad4ecca5442b41b79ab9ba49cf139507";

fn device<'a>(list: &'a Value, id: &str) -> Option<&'a Value> {
    list["devices"]
        .as_array()?
        .iter()
        .find(|device| device["id"] == id)
}

#[tokio::test]
async fn the_gateway_offers_what_the_home_can_expose_and_selects_nothing_by_itself() {
    let gateway = Gateway::start().await;
    let list = assert_ok(gateway.get("/exposure/matter").await);

    let plug = device(&list, PLUG).expect("the plug is offered");
    assert_eq!(plug["abilities"], json!(["switch"]));
    assert_eq!(plug["selected"], false);
    // A radiator thermostat with a setpoint of its own is offered as a thermostat.
    let radiator = device(&list, RADIATOR).expect("the radiator thermostat is offered");
    assert_eq!(radiator["abilities"], json!(["thermostat", "humidity"]));
    assert_eq!(radiator["selected"], false);
    assert!(
        list["devices"]
            .as_array()
            .unwrap()
            .iter()
            .all(|device| device["selected"] == false)
    );
}

#[tokio::test]
async fn a_selection_is_kept_across_a_restart_and_can_be_taken_back() {
    let gateway = Gateway::start().await;
    let path = format!("/exposure/matter/{PLUG}");
    let answer = assert_ok(gateway.put(&path, json!({"selected": true})).await);
    assert_eq!(answer["selected"], true);

    let (mock, schema) = gateway.stop().await;
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        schema: Some(schema),
        ..Options::default()
    })
    .await;
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(device(&list, PLUG).unwrap()["selected"], true);

    assert_ok(gateway.put(&path, json!({"selected": false})).await);
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(device(&list, PLUG).unwrap()["selected"], false);
}

#[tokio::test]
async fn the_environment_decides_only_the_first_time_whether_a_bridge_is_on() {
    let on = BridgeSettings {
        enabled_at_first: true,
        ..BRIDGE_OFF
    };
    let gateway = Gateway::start_with(Options {
        matter: on,
        ..Options::default()
    })
    .await;
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(list["active"], true);
    let list = assert_ok(gateway.get("/exposure/homekit").await);
    assert_eq!(list["active"], false);

    let answer = assert_ok(
        gateway
            .put("/exposure/matter", json!({"enabled": false}))
            .await,
    );
    assert_eq!(answer, json!({"enabled": false}));
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(list["active"], false);

    // The environment still says "on", but the person has switched it off.
    let (mock, schema) = gateway.stop().await;
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        schema: Some(schema),
        matter: on,
        ..Options::default()
    })
    .await;
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(list["active"], false);
}

#[tokio::test]
async fn the_devices_of_a_bridge_that_is_off_stay_selected() {
    let gateway = Gateway::start().await;
    let path = format!("/exposure/matter/{PLUG}");
    assert_ok(gateway.put(&path, json!({"selected": true})).await);
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(list["active"], false);
    assert_eq!(device(&list, PLUG).unwrap()["selected"], true);
}

#[tokio::test]
async fn an_unknown_protocol_or_device_is_not_found() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.status_of("/exposure/carrier-pigeon").await, 404);
    let (status, _) = gateway
        .put("/exposure/carrier-pigeon/x", json!({"selected": true}))
        .await;
    assert_eq!(status, 404);
    let (status, _) = gateway
        .put("/exposure/matter/nope", json!({"selected": true}))
        .await;
    assert_eq!(status, 404);
    let (status, _) = gateway
        .put("/exposure/carrier-pigeon", json!({"enabled": true}))
        .await;
    assert_eq!(status, 404);
    // Nothing was stored for the device that does not exist.
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert!(
        list["devices"]
            .as_array()
            .unwrap()
            .iter()
            .all(|device| device["selected"] == false)
    );
}

#[tokio::test]
async fn the_exposure_routes_need_a_login_like_the_rest() {
    let gateway = Gateway::start_with(Options {
        auth: basic("admin", "secret"),
        ..Options::default()
    })
    .await;
    assert_eq!(gateway.status_of("/exposure/matter").await, 401);
    let (status, _) = gateway
        .put(
            &format!("/exposure/matter/{PLUG}"),
            json!({"selected": true}),
        )
        .await;
    assert_eq!(status, 401);
    let (status, _) = gateway
        .put("/exposure/matter", json!({"enabled": true}))
        .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn without_matter_the_list_says_so_and_has_no_pairing_code() {
    let gateway = Gateway::start().await;
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert_eq!(list["active"], false);
    assert!(list["pairing"].is_null());
    // Selecting a device does not make a code appear while nothing serves Matter.
    assert_ok(
        gateway
            .put(
                &format!("/exposure/matter/{PLUG}"),
                json!({"selected": true}),
            )
            .await,
    );
    let list = assert_ok(gateway.get("/exposure/matter").await);
    assert!(list["pairing"].is_null());
}
