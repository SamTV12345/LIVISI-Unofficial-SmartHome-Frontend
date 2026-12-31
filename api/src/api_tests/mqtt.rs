use super::*;

#[tokio::test]
async fn the_broker_is_kept_and_its_password_is_never_shown() {
    let gateway = Gateway::start().await;
    let settings = assert_ok(gateway.get("/mqtt/settings").await);
    assert_eq!(settings["host"], "");
    assert_eq!(settings["port"], 1883);

    let broker = json!({"host": " broker.lan ", "port": 1883, "tls": false, "username": "sam", "password": "geheim"});
    assert_ok(gateway.put("/mqtt/settings", broker).await);
    // The page sends no password when nobody typed one.
    let again = json!({"host": "broker.lan", "port": 8883, "tls": true, "username": "sam"});
    let saved = assert_ok(gateway.put("/mqtt/settings", again).await);
    assert_eq!(saved["host"], "broker.lan");
    assert_eq!(saved["hasPassword"], true);
    assert!(!saved.to_string().contains("geheim"), "{saved}");
    let elsewhere = json!({"host": "other.lan", "port": 1883, "tls": false, "username": "sam"});
    let saved = assert_ok(gateway.put("/mqtt/settings", elsewhere).await);
    assert_eq!(saved["hasPassword"], false);

    for host in ["", "mqtt://broker", "a b"] {
        let wrong = json!({"host": host, "port": 1883, "tls": false, "username": ""});
        assert_eq!(gateway.put("/mqtt/settings", wrong).await.0, 400, "{host}");
    }
}

#[tokio::test]
async fn mqtt_is_offered_the_climate_with_its_humidity() {
    let gateway = Gateway::start().await;
    let list = assert_ok(gateway.get("/exposure/mqtt").await);
    assert_eq!(list["active"], false);
    let climate = list["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|device| device["name"] == "Raumklima")
        .unwrap();
    assert_eq!(climate["abilities"], json!(["thermostat", "humidity"]));
}
