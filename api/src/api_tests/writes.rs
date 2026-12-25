use super::*;

#[tokio::test]
async fn a_location_can_be_created_changed_and_deleted_through_the_gateway() {
    let gateway = Gateway::start().await;
    let (status, created) = gateway
        .post(
            "/location",
            json!({"id": "", "config": {"name": "Keller", "type": "Basement"}}),
        )
        .await;
    assert_eq!(status, 200, "{created}");
    let id = created["id"].as_str().unwrap().to_string();
    assert!(id.starts_with("created-location-"));
    assert_eq!(gateway.mock.locations().len(), 8);

    let updated = assert_ok(
        gateway
            .put(
                &format!("/location/{id}"),
                json!({"id": id, "config": {"name": "Dachboden", "type": "Attic"}}),
            )
            .await,
    );
    assert_eq!(updated["config"]["name"], "Dachboden");

    let deleted = assert_ok(gateway.delete(&format!("/location/{id}")).await);
    assert_eq!(deleted["id"], id);
    assert_eq!(gateway.mock.locations().len(), 7);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn deleting_an_unknown_location_is_a_gateway_error() {
    let gateway = Gateway::start().await;
    let (status, _) = gateway.delete("/location/nope").await;
    assert_eq!(status, 502);
    assert_eq!(gateway.status_of("/location/nope").await, 502);
}

#[tokio::test]
async fn a_message_can_be_marked_read_and_deleted() {
    let gateway = Gateway::start().await;
    let id = gateway.mock.messages()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (status, _) = gateway
        .put(&format!("/message/{id}"), json!({"read": true}))
        .await;
    assert_eq!(status, 200);
    assert_eq!(gateway.mock.messages()[0]["read"], true);

    let (status, _) = gateway.delete(&format!("/message/{id}")).await;
    assert_eq!(status, 200);
    assert_eq!(gateway.mock.messages().len(), 5);

    // The SHC does not know it anymore, which the gateway reports with the reason of the SHC.
    let (status, body) = gateway.delete(&format!("/message/{id}")).await;
    assert_eq!(status, 502);
    assert_eq!(body["errorcode"], 3000);
    let (status, _) = gateway
        .put(&format!("/message/{id}"), json!({"read": false}))
        .await;
    assert_eq!(status, 502);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn message_updates_need_a_boolean_read_flag() {
    let gateway = Gateway::start().await;
    let id = gateway.mock.messages()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = gateway
        .put(&format!("/message/{id}"), json!({"read": "yes"}))
        .await;
    assert!(status == 400 || status == 422, "status {status}");
    assert!(
        gateway
            .mock
            .requests_to("PUT", &format!("/message/{id}"))
            .is_empty()
    );
}

#[tokio::test]
async fn an_interaction_update_goes_to_the_shc_and_refreshes_the_cache() {
    let gateway = Gateway::start().await;
    let interactions = assert_ok(gateway.get("/interaction").await);
    let id = interactions[0]["id"].as_str().unwrap().to_string();
    let mut body = interactions[0].clone();
    body["name"] = json!("Flur Licht neu");

    let updated = assert_ok(gateway.put(&format!("/interaction/{id}"), body).await);
    assert_eq!(updated["name"], "Flur Licht neu");
    assert_eq!(gateway.mock.interactions()[0]["name"], "Flur Licht neu");

    let all = assert_ok(gateway.get("/api/all").await);
    let cached: Vec<&Value> = all["interactions"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    assert!(
        cached.iter().any(|i| i["name"] == "Flur Licht neu")
            || all["interactions"]["name"] == "Flur Licht neu",
        "the registry still has the old interaction: {}",
        all["interactions"]
    );
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn the_interaction_update_forwards_unknown_fields_untouched() {
    let gateway = Gateway::start().await;
    let interactions = assert_ok(gateway.get("/interaction").await);
    let id = interactions[0]["id"].as_str().unwrap().to_string();
    let mut body = interactions[0].clone();
    body["somethingNew"] = json!({"nested": [1, 2, 3]});
    assert_ok(gateway.put(&format!("/interaction/{id}"), body).await);
    let sent = gateway
        .mock
        .requests_to("PUT", &format!("/interaction/{id}"))
        .pop()
        .unwrap()
        .body
        .unwrap();
    assert_eq!(sent["somethingNew"], json!({"nested": [1, 2, 3]}));
}

#[tokio::test]
async fn an_action_reaches_the_shc_exactly_as_the_reference_describes_it() {
    let gateway = Gateway::start().await;
    let (status, result) = gateway
        .post(
            "/action",
            json!({
                "type": "SetState",
                "id": "",
                "namespace": "core.RWE",
                "target": "/capability/b1ca66cd756f48beadd6f5a2bf6d07e3",
                "params": {"brightness": {"type": "Constant", "value": 0}}
            }),
        )
        .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["resultCode"], "Success");
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_rejected_action_keeps_the_livisi_error_and_maps_its_status() {
    let gateway = Gateway::start().await;
    gateway.mock.fail(
        "POST",
        "/action",
        400,
        json!({"errorcode": 3001, "description": "invalid", "messages": []}),
        None,
    );
    let (status, body) = gateway
        .post("/action", json!({"type": "SetState", "id": "", "namespace": "core.RWE", "target": "/capability/x"}))
        .await;
    assert_eq!(status, 400);
    assert_eq!(body["errorcode"], 3001);
}

#[tokio::test]
async fn email_settings_are_written_through_and_cached() {
    let gateway = Gateway::start().await;
    let mut settings = assert_ok(gateway.get("/email/settings").await);
    settings["recipient_list"] = json!(["neu@example.org"]);
    let (status, _) = gateway.put("/email/settings", settings.clone()).await;
    assert_eq!(status, 204);
    assert_eq!(
        gateway.mock.email()["recipient_list"],
        json!(["neu@example.org"])
    );
    let all = assert_ok(gateway.get("/api/all").await);
    assert_eq!(all["email"]["recipient_list"], json!(["neu@example.org"]));
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn email_settings_with_missing_fields_are_not_sent_on() {
    let gateway = Gateway::start().await;
    let (status, _) = gateway
        .put("/email/settings", json!({"server_address": "x"}))
        .await;
    assert!(status == 400 || status == 422, "status {status}");
    assert!(
        gateway
            .mock
            .requests_to("PUT", "/email/settings")
            .is_empty()
    );
}

#[tokio::test]
async fn a_failed_email_update_does_not_touch_the_cache() {
    let gateway = Gateway::start().await;
    let before = assert_ok(gateway.get("/api/all").await)["email"].clone();
    let mut settings = assert_ok(gateway.get("/email/settings").await);
    settings["server_address"] = json!("changed.example.org");
    gateway.mock.fail(
        "PUT",
        "/email/settings",
        500,
        json!({"errorcode": 1000}),
        None,
    );
    let (status, _) = gateway.put("/email/settings", settings).await;
    assert_eq!(status, 502);
    let after = assert_ok(gateway.get("/api/all").await)["email"].clone();
    assert_eq!(before, after);
}

#[tokio::test]
async fn unmounting_the_usb_storage_calls_the_shc() {
    let gateway = Gateway::start().await;
    let response = gateway
        .http
        .get(gateway.url("/unmount"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.text().await.unwrap(), "USB storage unmounted.");
    assert_eq!(gateway.mock.requests_to("GET", "/unmount").len(), 1);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn triggering_an_interaction_falls_back_to_an_action() {
    let gateway = Gateway::start().await;
    let interactions = assert_ok(gateway.get("/interaction").await);
    let id = interactions[0]["id"].as_str().unwrap();
    let (status, body) = gateway
        .post(&format!("/interaction/{id}/trigger"), json!({}))
        .await;
    assert_eq!(status, 200, "{body}");
    let actions = gateway.mock.requests_to("POST", "/action");
    assert_eq!(actions.len(), 1);
    assert_eq!(
        actions[0].body.as_ref().unwrap()["target"],
        format!("/interaction/{id}")
    );
    // The two direct routes do not exist on the SHC (the reference documents
    // none), so they show up as contract violations; nothing else may.
    let others: Vec<String> = gateway
        .mock
        .violations()
        .into_iter()
        .filter(|v| !v.contains("/trigger") && !v.contains("/execute"))
        .collect();
    assert!(others.is_empty(), "{others:?}");
}

#[tokio::test]
async fn a_device_update_goes_to_the_shc_and_refreshes_the_cache() {
    let gateway = Gateway::start().await;
    let mut body = gateway.mock.devices()[0].clone();
    let id = body["id"].as_str().unwrap().to_string();
    // The reference wants an object here; the recorded device has null.
    body.as_object_mut().unwrap().remove("volatile");
    body["config"]["name"] = json!("Flur Lampe neu");

    let updated = assert_ok(gateway.put(&format!("/device/{id}"), body).await);
    assert_eq!(updated["config"]["name"], "Flur Lampe neu");
    assert_eq!(
        gateway.mock.devices()[0]["config"]["name"],
        "Flur Lampe neu"
    );

    let cached = assert_ok(gateway.get("/device").await);
    assert_eq!(cached[&id]["config"]["name"], "Flur Lampe neu");
    gateway.mock.assert_clean();
}

/// The UI sends the device back as it got it: with what the gateway added, with empty fields, and
/// without the settings the gateway does not know.
#[tokio::test]
async fn a_device_as_the_ui_has_it_is_saved_without_harming_what_the_controller_stores() {
    let gateway = Gateway::start().await;
    let mut stored = gateway.mock.devices();
    let id = stored[0]["id"].as_str().unwrap().to_string();
    stored[0]["config"]["ledState"] = json!("on");
    stored[0]["config"]
        .as_object_mut()
        .unwrap()
        .remove("pairedSince");
    stored[0].as_object_mut().unwrap().remove("volatile");
    gateway.mock.set_devices(stored.clone());

    let all = assert_ok(gateway.get("/api/all").await);
    let mut body = all["devices"][&id].clone();
    assert!(body["volatile"].is_null() && body.get("locationData").is_some());
    body["config"]["name"] = json!("Anlage");
    body["tags"]["type"] = json!("THifiId");
    assert_ok(gateway.put(&format!("/device/{id}"), body).await);

    let mut expected = stored[0].clone();
    expected["config"]["name"] = json!("Anlage");
    expected["tags"]["type"] = json!("THifiId");
    assert_eq!(gateway.mock.devices()[0], expected);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_device_found_by_the_search_is_added_with_post_and_shows_up_in_the_cache() {
    let gateway = Gateway::start().await;
    let before = gateway.mock.devices().as_array().unwrap().len();
    let mut body = gateway.mock.devices()[0].clone();
    body.as_object_mut().unwrap().remove("volatile");
    body["id"] = json!("914120036518ffffffffffffffffffff");
    body["config"]["name"] = json!("Neuer Zwischenstecker");

    assert_ok(gateway.post("/device", body).await);

    assert_eq!(gateway.mock.devices().as_array().unwrap().len(), before + 1);
    let cached = assert_ok(gateway.get("/device").await);
    assert_eq!(
        cached["914120036518ffffffffffffffffffff"]["config"]["name"],
        "Neuer Zwischenstecker"
    );
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn capability_settings_change_on_the_shc_and_everything_else_of_it_stays() {
    let gateway = Gateway::start().await;
    let mut capabilities = gateway.mock.capabilities();
    // The controller's reference wants it on a PUT; the fixture leaves it out.
    capabilities[0]["class"] = json!("Actuator");
    let id = capabilities[0]["id"].as_str().unwrap().to_string();
    gateway.mock.set_capabilities(capabilities);
    let stored = assert_ok(gateway.get(&format!("/capability/{id}")).await);

    let (status, _) = gateway
        .put(
            &format!("/capability/{id}/config"),
            json!({"valveType": "NormalOpen"}),
        )
        .await;
    assert_eq!(status, 204);

    let mut expected = stored.clone();
    expected["config"]["valveType"] = json!("NormalOpen");
    let after = assert_ok(gateway.get(&format!("/capability/{id}")).await);
    assert_eq!(after, expected);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn settings_of_an_unknown_capability_are_a_gateway_error() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.status_of("/capability/nope").await, 502);
    let (status, _) = gateway
        .put(
            "/capability/nope/config",
            json!({"valveType": "NormalOpen"}),
        )
        .await;
    assert_eq!(status, 502);
}

#[tokio::test]
async fn installing_a_driver_goes_to_the_shc_as_the_original_app_does() {
    let gateway = Gateway::start().await;
    assert_ok(
        gateway
            .post("/product/CosipDevices.RWE/install", json!({}))
            .await,
    );
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_deleted_device_is_gone_from_the_shc_and_the_cache_and_the_others_stay() {
    let gateway = Gateway::start().await;
    let shc_before = gateway.mock.devices().as_array().unwrap().len();
    let cached_before = assert_ok(gateway.get("/device").await)
        .as_object()
        .unwrap()
        .len();
    let id = gateway.mock.devices()[0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    assert_ok(gateway.delete(&format!("/device/{id}")).await);

    assert_eq!(
        gateway.mock.devices().as_array().unwrap().len(),
        shc_before - 1
    );
    let cached = assert_ok(gateway.get("/device").await);
    assert!(cached.get(&id).is_none(), "the cache still has the device");
    assert_eq!(cached.as_object().unwrap().len(), cached_before - 1);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn changing_a_device_the_shc_does_not_know_is_a_gateway_error() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.delete("/device/nope").await.0, 502);
}

#[tokio::test]
async fn home_setup_is_written_through_with_unknown_fields_kept() {
    let gateway = Gateway::start().await;
    let mut setup = assert_ok(gateway.get("/home/setup").await);
    setup["config"]["name"] = json!("Ferienhaus");
    setup["config"]["livingArea"] = json!(80);
    setup["config"]["futureField"] = json!("bleibt");
    let (status, _) = gateway.put("/home/setup", setup).await;
    assert_eq!(status, 200);
    let stored = gateway.mock.home_setup();
    assert_eq!(stored["config"]["name"], "Ferienhaus");
    assert_eq!(stored["config"]["livingArea"], 80);
    assert_eq!(stored["config"]["futureField"], "bleibt");
    assert_eq!(stored["config"]["postCode"], "66359");
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_broken_home_setup_is_not_sent_on() {
    let gateway = Gateway::start().await;
    let (status, _) = gateway
        .put("/home/setup", json!({"config": {"livingArea": "viel"}}))
        .await;
    assert!(status == 400 || status == 422, "status {status}");
    assert!(gateway.mock.requests_to("PUT", "/home/setup").is_empty());
}

#[tokio::test]
async fn a_new_interaction_is_created_on_the_shc_and_shows_up_in_the_cache() {
    let gateway = Gateway::start().await;
    let before = gateway.mock.interactions().len();
    let mut template = assert_ok(gateway.get("/interaction").await)[0].clone();
    template["name"] = json!("Neu");
    template["id"] = json!("");

    let created = assert_ok(gateway.post("/interaction", template).await);
    assert_eq!(created["name"], "Neu");
    let id = created["id"].as_str().unwrap().to_string();
    assert!(!id.is_empty());
    assert_eq!(gateway.mock.interactions().len(), before + 1);

    let listed = assert_ok(gateway.get("/interaction").await);
    assert!(listed.as_array().unwrap().iter().any(|i| i["id"] == id));
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn a_deleted_interaction_is_gone_from_the_shc_and_the_cache() {
    let gateway = Gateway::start().await;
    let id = assert_ok(gateway.get("/interaction").await)[0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let before = gateway.mock.interactions().len();

    let (status, _) = gateway.delete(&format!("/interaction/{id}")).await;
    assert_eq!(status, 200);
    assert_eq!(gateway.mock.interactions().len(), before - 1);
    let listed = assert_ok(gateway.get("/interaction").await);
    assert!(!listed.as_array().unwrap().iter().any(|i| i["id"] == id));
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn deleting_an_unknown_interaction_is_an_error_and_changes_nothing() {
    let gateway = Gateway::start().await;
    let before = gateway.mock.interactions().len();
    let (status, _) = gateway.delete("/interaction/does-not-exist").await;
    assert_eq!(status, 502);
    assert_eq!(gateway.mock.interactions().len(), before);
}

#[tokio::test]
async fn the_factory_reset_of_the_controller_goes_through_unchanged() {
    let gateway = Gateway::start().await;
    let action = json!({
        "id": "0123456789abcdef0123456789abcdef",
        "type": "FactoryReset",
        "target": "/device/3ab75667305a4db88fa62c3944fda20a",
        "namespace": "core.RWE"
    });

    let answer = assert_ok(gateway.post("/action", action.clone()).await);

    assert_eq!(answer["type"], "FactoryReset");
    let sent = gateway.mock.requests_to("POST", "/action");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].body.clone().unwrap(), action);
}
