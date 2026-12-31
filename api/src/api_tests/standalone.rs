//! The gateway without an SHC. Nothing may be blamed on a controller that does not exist.

use super::*;

const DEVICE: &str = "3311cf";

async fn standalone() -> Gateway {
    let mut mock = MockShc::start().await;
    mock.shutdown();
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        mode: Mode::Standalone,
        ..Options::default()
    })
    .await;
    // Pairing needs a radio, so the outcome of one is put where the gateway keeps it.
    Database::connect(&url_in(&gateway.schema))
        .unwrap()
        .client()
        .await
        .unwrap()
        .execute(
            "insert into shc_paired_devices (address, sgtin, security_sequence, device_type)
             values ($1, '3014f7489c59450000008ea6', '\\x00000001', 'PSS')",
            &[&DEVICE],
        )
        .await
        .unwrap();
    gateway
}

fn lamp() -> Value {
    json!({
        "id": DEVICE, "type": "PSS", "location": "/location/room-1",
        "config": {"name": "Stehlampe"},
        "tags": {"typeCategory": "TCLightId", "type": "TLampIdTag"}
    })
}

#[tokio::test]
async fn a_device_keeps_what_the_user_gave_it_and_can_be_removed() {
    let gateway = standalone().await;
    let path = format!("/device/{DEVICE}");
    assert_ok(gateway.put(&path, lamp()).await);

    let all = assert_ok(gateway.get("/api/all").await);
    let device = &all["devices"][DEVICE];
    assert_eq!(device["config"]["name"], "Stehlampe", "{device}");
    assert_eq!(device["tags"], lamp()["tags"]);

    assert_ok(gateway.delete(&path).await);
    let all = assert_ok(gateway.get("/api/all").await);
    assert!(all["devices"].get(DEVICE).is_none(), "{}", all["devices"]);

    // It is gone for good, not only from the list.
    let (status, body) = gateway.delete(&path).await;
    assert_eq!(status, 500, "{body}");
    assert_eq!(body["error"], "No such device");
}

#[tokio::test]
async fn every_page_can_be_read() {
    let gateway = standalone().await;
    // A handler of the ConfigRefreshed event saves the configuration in the background,
    // and before that there is nothing to restore.
    gateway
        .eventually("/events/deliveries?status=done", |deliveries| {
            deliveries.as_array().is_some_and(|all| {
                all.iter().any(|delivery| {
                    delivery["handler"]
                        .as_str()
                        .is_some_and(|handler| handler.contains("snapshot"))
                })
            })
        })
        .await;
    for path in [
        "/status",
        "/users",
        "/device",
        "/device/states",
        "/capability",
        "/capability/states",
        "/product",
        "/product/hash",
        "/message",
        "/location",
        "/relationship",
        "/localtoken",
        "/interaction",
        "/usb_storage",
        "/userstorage",
        "/email/settings",
        "/home/setup",
        "/api/all",
        "/restore",
        "/notifications",
        "/device-keys",
        "/image?camera=abc",
        "/exposure/matter",
        "/exposure/homekit",
        "/rules",
        "/heating-report",
        "/watchdog",
        "/exposure/mqtt",
        "/mqtt/settings",
        "/message-templates",
        "/sentry/settings",
        "/events/stats",
    ] {
        let (status, body) = gateway.get(path).await;
        assert_eq!(status, 200, "{path}: {body}");
    }
}

#[tokio::test]
async fn what_the_gateway_cannot_do_is_said_and_not_blamed_on_a_controller() {
    let gateway = standalone().await;
    let action = json!({
        "id": "00000000000000000000000000000001", "type": "SetState",
        "namespace": "core.RWE", "target": "/capability/abc", "params": {}
    });
    let interaction = json!({"id": "x"});
    for (what, (status, body)) in [
        ("a command", gateway.post("/action", action).await),
        (
            "a scenario",
            gateway.post("/interaction", interaction).await,
        ),
        (
            "running a scenario",
            gateway.post("/interaction/x/trigger", json!({})).await,
        ),
        (
            "a driver",
            gateway.post("/product/x/install", json!({})).await,
        ),
        ("a test mail", gateway.get("/email/test").await),
        ("USB", gateway.get("/unmount").await),
        ("a picture", gateway.get("/image/abc").await),
        (
            "removing itself",
            gateway.delete("/device/standalone-controller").await,
        ),
        (
            "changing itself",
            gateway
                .put("/device/standalone-controller", json!({}))
                .await,
        ),
    ] {
        assert_eq!(status, 501, "{what}: {body}");
        assert!(body["error"].is_string(), "{what}: {body}");
    }
}

#[tokio::test]
async fn the_place_of_the_home_is_kept_and_gives_the_sun_times() {
    let gateway = standalone().await;
    assert_eq!(gateway.status_of("/service/sun-times").await, 400);
    let setup = json!({"config": {"geoLocation": "49.28,6.80", "postCode": "66359"}});
    for _ in 0..2 {
        assert_eq!(gateway.put("/home/setup", setup.clone()).await.0, 200);
    }
    let stored = assert_ok(gateway.get("/home/setup").await);
    assert_eq!(stored["config"]["geoLocation"], "49.28,6.80");
    assert_eq!(stored["config"]["postCode"], "66359");
    assert_ok(gateway.get("/service/sun-times").await);
}

#[tokio::test]
async fn a_picture_of_a_controller_is_missing_and_not_unreachable() {
    let gateway = standalone().await;
    assert_eq!(gateway.status_of("/images/none.png").await, 404);
}
