use super::*;

const PLUG: &str = "3ab75667305a4db88fa62c3944fda20a";

fn kinds(answer: &Value) -> Vec<(&str, &str)> {
    let troubles = answer["troubles"].as_array().unwrap();
    troubles
        .iter()
        .map(|trouble| {
            (
                trouble["kind"].as_str().unwrap(),
                trouble["name"].as_str().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_device_the_controller_does_not_reach_is_shown_and_so_is_a_silent_controller() {
    let gateway = Gateway::start().await;
    assert_eq!(kinds(&assert_ok(gateway.get("/watchdog").await)), []);

    let states = json!([{"id": PLUG, "state": {"isReachable": {"value": false, "lastChanged": "2026-12-31T10:00:00Z"}}}]);
    gateway
        .mock
        .fail("GET", "/device/states", 200, states, None);
    let answer = assert_ok(gateway.get("/watchdog").await);
    assert_eq!(kinds(&answer), [("device", "Audio+Kamera")]);
    assert_eq!(answer["troubles"][0]["told"], false);

    gateway.mock.stop_failing();
    gateway.mock.fail_everything(500);
    let answer = assert_ok(gateway.get("/watchdog").await);
    assert_eq!(
        kinds(&answer),
        [("device", "Audio+Kamera"), ("controller", "Zentrale")]
    );

    gateway.mock.stop_failing();
    assert_eq!(kinds(&assert_ok(gateway.get("/watchdog").await)), []);
}

#[tokio::test]
async fn what_is_watched_is_kept_across_a_restart() {
    let gateway = Gateway::start().await;
    let mut settings = assert_ok(gateway.get("/watchdog").await)["settings"].clone();
    assert_eq!(settings["heating"], true);
    assert_eq!(settings["sms"], false);
    settings["heating"] = json!(false);
    assert_ok(gateway.put("/watchdog", settings.clone()).await);
    let (mock, schema) = gateway.stop().await;
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        schema: Some(schema),
        ..Options::default()
    })
    .await;
    let answer = assert_ok(gateway.get("/watchdog").await);
    assert_eq!(answer["settings"], settings);
}
