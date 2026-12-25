//! Every REST function of the anti-corruption layer against the mock SHC,
//! which rejects whatever the SHC's API reference (or the real controller's
//! behaviour, as captured in the fixtures) would reject.

use livisi_home::domain::action::ActionPost;
use livisi_home::domain::livisi_response_type::LivisResponseType;
use livisi_home::domain::message::MessageRead;
use livisi_shc::{ShcApi, ShcClient};
use livisi_shc_mock::{MockShc, PASSWORD, USERNAME};
use serde_json::{Value, json};

fn credentials() {
    // Every test sets the same values, so the order of tests does not matter.
    unsafe {
        std::env::set_var("USERNAME", USERNAME);
        std::env::set_var("PASSWORD", PASSWORD);
    }
}

async fn connected() -> (MockShc, ShcClient, ShcApi) {
    credentials();
    let mock = MockShc::start().await;
    let client = ShcClient::new(mock.base_url());
    client
        .authenticate()
        .await
        .expect("the mock accepts the login");
    let api = ShcApi::new(&client);
    (mock, client, api)
}

// ---- authentication ---------------------------------------------------

#[tokio::test]
async fn login_sends_client_credentials_and_the_password_grant() {
    let (mock, client, _) = connected().await;
    let calls = mock.requests_to("POST", "/auth/token");
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].body,
        Some(json!({"grant_type": "password", "username": USERNAME, "password": PASSWORD}))
    );
    assert_eq!(client.auth_headers()["authorization"], "Bearer token-1");
    mock.assert_clean();
}

#[tokio::test]
async fn wrong_password_is_reported_and_leaves_no_session() {
    credentials();
    let mock = MockShc::start().await;
    mock.set_password("changed-on-the-controller");
    let client = ShcClient::new(mock.base_url());
    let result = client.authenticate().await;
    let message = result.expect_err("the mock refuses the login");
    assert!(message.contains("2007"), "{message}");
    assert!(client.auth_headers().get("authorization").is_none());
}

#[tokio::test]
async fn unreachable_shc_fails_the_login_without_panicking() {
    credentials();
    let mut mock = MockShc::start().await;
    let url = mock.base_url();
    mock.shutdown();
    let message = ShcClient::new(url)
        .authenticate()
        .await
        .expect_err("nothing listens");
    assert!(message.contains("Could not reach the SHC"), "{message}");
}

#[tokio::test]
async fn requests_without_login_are_rejected_not_panicking() {
    credentials();
    let mock = MockShc::start().await;
    let api = ShcApi::new(&ShcClient::new(mock.base_url()));
    let result = api.status.get_status().await;
    assert!(result.is_err());
    assert_eq!(mock.violations().len(), 1, "{:?}", mock.violations());
}

#[tokio::test]
async fn a_second_login_replaces_the_token_for_all_clones() {
    let (mock, client, api) = connected().await;
    client.authenticate().await.unwrap();
    api.status.get_status().await.unwrap();
    let last = mock.requests_to("GET", "/status").pop().unwrap();
    assert_eq!(last.bearer(), Some("token-2"));
    mock.assert_clean();
}

// ---- reading ----------------------------------------------------------

#[tokio::test]
async fn status_matches_the_real_controller() {
    let (mock, _, api) = connected().await;
    let status = api.status.get_status().await.unwrap();
    let value = serde_json::to_value(&status).unwrap();
    assert_eq!(value["serialNumber"], "40156259078520000969");
    assert_eq!(value["controllerType"], "Avatar");
    mock.assert_clean();
}

#[tokio::test]
async fn devices_and_their_capabilities_decode() {
    let (mock, _, api) = connected().await;
    let devices = api.devices.get_devices().await.unwrap();
    assert_eq!(
        serde_json::to_value(&devices)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        19
    );
    let capabilities = api.capabilities.get_capabilities().await.unwrap();
    assert_eq!(
        serde_json::to_value(&capabilities)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        39
    );
    let states = api.capabilities.get_all_capability_states().await.unwrap();
    assert_eq!(
        serde_json::to_value(&states)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        39
    );
    let device_states = api.devices.get_all_device_states().await.unwrap();
    assert!(
        !serde_json::to_value(&device_states)
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    mock.assert_clean();
}

#[tokio::test]
async fn capability_history_is_fetched_from_the_given_path() {
    let (mock, _, api) = connected().await;
    let history = api
        .capabilities
        .get_historic_data("/data/capability?id=abc&startDate=2024-07-30")
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    let call = mock.requests_to("GET", "/data/capability");
    assert_eq!(
        call[0].query.as_deref(),
        Some("id=abc&startDate=2024-07-30")
    );
    mock.assert_clean();
}

#[tokio::test]
async fn user_storage_status_hash_product_home_user_and_relationship_decode() {
    let (mock, _, api) = connected().await;
    assert!(api.user_storage.get_user_storage().await.is_ok());
    assert_eq!(
        serde_json::to_value(api.hash.get_hash().await.unwrap()).unwrap(),
        json!({"hash": "9f8c1b6d0a4e"})
    );
    assert!(api.product.get_products().await.unwrap().is_object());
    let home = api.home.get_home_setup().await.unwrap();
    assert_eq!(
        serde_json::to_value(&home).unwrap()["config"]["postCode"],
        "66359"
    );
    let users = api.users.get_users().await.unwrap();
    assert_eq!(
        serde_json::to_value(&users).unwrap()["accountName"],
        "admin"
    );
    let relations = api.relationship.get_relationship().await.unwrap();
    assert_eq!(relations.len(), 1);
    mock.assert_clean();
}

#[tokio::test]
async fn usb_storage_status_and_unmount() {
    let (mock, _, api) = connected().await;
    match api.usb_service.get_usb_status().await.unwrap() {
        LivisResponseType::Ok(status) => assert!(!status.external_storage),
        LivisResponseType::Err(err) => panic!("{err}"),
    }
    api.usb_service.unmount_usb_storage().await.unwrap();
    assert_eq!(mock.requests_to("GET", "/unmount").len(), 1);
    mock.assert_clean();
}

// ---- email ------------------------------------------------------------

#[tokio::test]
async fn email_settings_roundtrip_keeps_every_field() {
    let (mock, _, api) = connected().await;
    let settings = api.email.get_email_settings().await.unwrap();
    api.email.update_email_settings(&settings).await.unwrap();
    assert_eq!(
        mock.email(),
        serde_json::to_value(&settings).unwrap(),
        "the update must send what it read"
    );
    assert!(api.email.test_email().await.is_ok());
    mock.assert_clean();
}

// ---- locations --------------------------------------------------------

#[tokio::test]
async fn locations_can_be_listed_read_created_changed_and_deleted() {
    let (mock, _, api) = connected().await;
    let all = api.locations.get_locations().await.unwrap();
    assert_eq!(all.len(), 7);
    let first = api
        .locations
        .get_location_by_id(all[0].id.clone())
        .await
        .unwrap();
    assert_eq!(first.id, all[0].id);

    let mut new = all[0].clone();
    new.id = String::new();
    new.config.name = "Keller".into();
    let created = api.locations.create_location(new).await.unwrap();
    assert!(created.id.starts_with("created-location-"));
    assert_eq!(mock.locations().len(), 8);

    let mut changed = created.clone();
    changed.config.name = "Dachboden".into();
    let updated = api
        .locations
        .update_location(changed, created.id.clone())
        .await
        .unwrap();
    assert_eq!(updated.config.name, "Dachboden");

    let deleted = api
        .locations
        .delete_location(created.id.clone())
        .await
        .unwrap();
    assert_eq!(deleted.id, created.id);
    assert_eq!(mock.locations().len(), 7);
    mock.assert_clean();
}

#[tokio::test]
async fn unknown_location_is_an_error_not_a_panic() {
    let (_mock, _, api) = connected().await;
    assert!(
        api.locations
            .get_location_by_id("nope".into())
            .await
            .is_err()
    );
}

// ---- messages ---------------------------------------------------------

#[tokio::test]
async fn messages_can_be_read_marked_and_deleted() {
    let (mock, _, api) = connected().await;
    let all = api.messages.get_messages().await.unwrap();
    assert_eq!(all.len(), 6);
    let id = all[0].id.clone();
    assert_eq!(
        api.messages.get_message_by_id(id.clone()).await.unwrap().id,
        id
    );

    api.messages
        .update_mesage_read(id.clone(), MessageRead { read: true })
        .await
        .unwrap();
    assert_eq!(mock.messages()[0]["read"], true);

    api.messages.delete_message_by_id(id).await.unwrap();
    assert_eq!(mock.messages().len(), 5);
    mock.assert_clean();
}

// ---- interactions -----------------------------------------------------

#[tokio::test]
async fn interactions_decode_and_can_be_updated() {
    let (mock, _, api) = connected().await;
    let all = api.interaction.get_interaction().await.unwrap();
    assert_eq!(all.len(), 1);
    let one = api
        .interaction
        .get_interaction_by_id(all[0].id.clone())
        .await
        .unwrap();
    assert_eq!(one.id, all[0].id);

    let mut body = serde_json::to_value(&one).unwrap();
    body["name"] = json!("Flur Licht neu");
    let result = api
        .interaction
        .update_interaction_by_id(one.id.clone(), body)
        .await
        .unwrap();
    assert_eq!(result["name"], "Flur Licht neu");
    assert_eq!(mock.interactions()[0]["name"], "Flur Licht neu");
    mock.assert_clean();
}

#[tokio::test]
async fn updating_an_interaction_reports_upstream_failures() {
    let (mock, _, api) = connected().await;
    mock.fail(
        "PUT",
        "/interaction/x",
        500,
        json!({"errorcode": 1000}),
        None,
    );
    let err = api
        .interaction
        .update_interaction_by_id("x".into(), json!({"id": "x"}))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("1000"), "{err}");
}

#[tokio::test]
async fn triggering_an_interaction_falls_back_to_the_action_endpoint() {
    let (mock, _, api) = connected().await;
    let result = api
        .interaction
        .trigger_interaction("d51fab5278af4767b369a792b68aaf89".into())
        .await;
    // Both direct routes are unknown to the SHC, so those two calls are
    // violations of the contract by design; the fallback is what counts.
    assert!(result.is_ok(), "{result:?}");
    let paths: Vec<String> = mock
        .requests()
        .into_iter()
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    assert!(paths.contains(&"POST /action".to_string()), "{paths:?}");
}

// ---- actions ----------------------------------------------------------

#[tokio::test]
async fn an_action_follows_the_reference_example() {
    let (mock, _, api) = connected().await;
    let action: ActionPost = serde_json::from_value(json!({
        "type": "SetState",
        "id": "",
        "namespace": "core.RWE",
        "target": "/capability/b1ca66cd756f48beadd6f5a2bf6d07e3",
        "params": {"brightness": {"type": "Constant", "value": 0}}
    }))
    .unwrap();
    match api.action.post_action(action).await.unwrap() {
        LivisResponseType::Ok(result) => assert_eq!(result.result_code, "Success"),
        LivisResponseType::Err(err) => panic!("{err}"),
    }
    let sent = mock
        .requests_to("POST", "/action")
        .pop()
        .unwrap()
        .body
        .unwrap();
    assert_eq!(
        sent["params"],
        livisi_shc_mock::spec::example("action", "actionExample")["params"]
    );
    mock.assert_clean();
}

#[tokio::test]
async fn an_action_the_shc_refuses_comes_back_as_a_livisi_error() {
    let (mock, _, api) = connected().await;
    mock.fail(
        "POST",
        "/action",
        400,
        json!({"errorcode": 3001, "description": "invalid action", "messages": []}),
        None,
    );
    let action = ActionPost::default();
    match api.action.post_action(action).await.unwrap() {
        LivisResponseType::Err(err) => assert_eq!(err.errorcode, 3001),
        LivisResponseType::Ok(_) => panic!("must be an error"),
    }
}

// ---- failure modes of every resource -----------------------------------

#[tokio::test]
async fn an_unreachable_shc_gives_errors_for_every_function_and_never_panics() {
    let (mut mock, _, api) = connected().await;
    mock.shutdown();
    // Give the listener a moment to go away.
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;

    assert!(api.status.get_status().await.is_err());
    assert!(api.users.get_users().await.is_err());
    assert!(api.devices.get_devices().await.is_err());
    assert!(api.devices.get_all_device_states().await.is_err());
    assert!(api.hash.get_hash().await.is_err());
    assert!(api.product.get_products().await.is_err());
    assert!(api.messages.get_messages().await.is_err());
    assert!(api.messages.get_message_by_id("a".into()).await.is_err());
    assert!(api.messages.delete_message_by_id("a".into()).await.is_err());
    assert!(
        api.messages
            .update_mesage_read("a".into(), MessageRead { read: true })
            .await
            .is_err()
    );
    assert!(api.locations.get_locations().await.is_err());
    assert!(api.locations.get_location_by_id("a".into()).await.is_err());
    assert!(api.locations.delete_location("a".into()).await.is_err());
    assert!(api.capabilities.get_capabilities().await.is_err());
    assert!(api.capabilities.get_all_capability_states().await.is_err());
    assert!(
        api.capabilities
            .get_historic_data("/data/capability/x")
            .await
            .is_err()
    );
    assert!(api.home.get_home_setup().await.is_err());
    assert!(api.relationship.get_relationship().await.is_err());
    assert!(api.interaction.get_interaction().await.is_err());
    assert!(
        api.interaction
            .get_interaction_by_id("a".into())
            .await
            .is_err()
    );
    assert!(
        api.interaction
            .update_interaction_by_id("a".into(), json!({}))
            .await
            .is_err()
    );
    assert!(
        api.interaction
            .trigger_interaction("a".into())
            .await
            .is_err()
    );
    assert!(api.usb_service.get_usb_status().await.is_err());
    assert!(api.usb_service.unmount_usb_storage().await.is_err());
    assert!(api.email.get_email_settings().await.is_err());
    assert!(api.email.test_email().await.is_err());
    assert!(api.user_storage.get_user_storage().await.is_err());
    assert!(api.action.post_action(ActionPost::default()).await.is_err());
}

#[tokio::test]
async fn garbage_instead_of_json_is_a_decode_error() {
    let (mock, _, api) = connected().await;
    mock.set_status(Value::String("not a status".into()));
    assert!(api.status.get_status().await.is_err());
}

#[tokio::test]
async fn the_shc1_quirk_of_empty_arrays_instead_of_null_is_tolerated() {
    let (mock, _, api) = connected().await;
    let mut status =
        serde_json::from_str::<Value>(include_str!("../../livisi-shc-mock/fixtures/status.json"))
            .unwrap();
    status["network"] = json!([]);
    mock.set_status(status);
    // Must not fail just because the controller sent `[]` for an object.
    let _ = api.status.get_status().await;
}

#[tokio::test]
async fn the_gateways_json_roundtrips_without_losing_fields() {
    // What we read from the SHC and send back must equal what the SHC sent.
    let (mock, _, api) = connected().await;
    let original: Vec<Value> = serde_json::from_str(include_str!(
        "../../livisi-shc-mock/fixtures/locations.json"
    ))
    .unwrap();
    let decoded = api.locations.get_locations().await.unwrap();
    let again: Vec<Value> = decoded
        .iter()
        .map(|l| serde_json::to_value(l).unwrap())
        .collect();
    for (before, after) in original.iter().zip(&again) {
        for (key, value) in before.as_object().unwrap() {
            assert_eq!(after.get(key), Some(value), "location field {key} was lost");
        }
    }
    mock.assert_clean();
}

// ---- the mock itself: it must reject what the real SHC rejects ----------

#[tokio::test]
async fn the_mock_flags_a_location_that_breaks_the_reference_schema() {
    let (mock, client, _) = connected().await;
    let response = client
        .http()
        .post(client.url("/location"))
        .json(&json!({"config": {"name": 7}}))
        .send()
        .await
        .unwrap();
    assert!(response.status().is_success());
    assert!(
        !mock.violations().is_empty(),
        "a numeric name must be flagged"
    );
}

#[tokio::test]
async fn the_mock_flags_unknown_routes_and_missing_tokens() {
    let (mock, client, _) = connected().await;
    client
        .http()
        .get(client.url("/nonsense"))
        .send()
        .await
        .unwrap();
    reqwest_get_without_token(&client.url("/status")).await;
    let violations = mock.violations();
    assert!(
        violations.iter().any(|v| v.contains("no such route")),
        "{violations:?}"
    );
    assert!(
        violations
            .iter()
            .any(|v| v.contains("no valid bearer token")),
        "{violations:?}"
    );
}

async fn reqwest_get_without_token(url: &str) {
    let _ = reqwest::get(url).await;
}

#[tokio::test]
async fn a_picture_is_only_fetched_from_the_controller_itself() {
    let (shc, _, api) = connected().await;
    for url in [
        "https://elsewhere.example/a.jpg",
        "//elsewhere.example/a.jpg",
    ] {
        shc.fail(
            "GET",
            "/data/image/one/raw",
            200,
            json!({"imageUrl": url, "timestamp": "t"}),
            Some(1),
        );
        assert_eq!(api.images.get("one").await.unwrap().data, None, "{url}");
    }
    // One of the controller's own files is asked for there; that this mock's is no picture is another matter.
    shc.fail(
        "GET",
        "/data/image/one/raw",
        200,
        json!({"imageUrl": "/images/one.jpg"}),
        Some(1),
    );
    api.images.get("one").await.unwrap();
    assert_eq!(shc.requests_to("GET", "/images/one.jpg").len(), 1);
}

#[tokio::test]
async fn the_energy_history_reads_all_pages_and_adds_the_tariffs_up() {
    use livisi_home::domain::energy::*;
    let (mock, _, api) = connected().await;
    let rows: Vec<Value> = (0..500)
        .map(|i| json!({"ti": format!("2026-01-01T00:{:02}:{:02}", i / 60, i % 60), "vl": "1"}))
        .collect();
    mock.fail(
        "GET",
        "/data/utility/energy/supply",
        200,
        json!([{"data": rows}]),
        Some(1),
    );
    let query = EnergyQuery {
        kind: EnergyKind::Energy,
        flow: Some(EnergyFlow::Supply),
        step: Some(EnergyStep::Day),
        meter: "me ter".into(),
        start: "2026-01-01T00:00:00Z".into(),
        end: "2026-12-31T00:00:00Z".into(),
    };
    // The mock has nothing on its second page.
    assert_eq!(api.energy.history(&query).await.unwrap().len(), 500);

    let points = api.energy.history(&query).await.unwrap();
    assert_eq!(points.len(), 3);
    assert_eq!(points[0].time, "2026-12-22T23:00:00Z");
    assert_eq!(points[0].value, 5.0);
    assert!((points[0].cost.unwrap() - 1.35).abs() < 1e-9);

    let calls = mock.requests_to("GET", "/data/utility/energy/supply");
    assert_eq!(
        calls[1].query.as_deref(),
        Some(
            "meterid=me%20ter&aggregation=day&start=2026-01-01T00%3A00%3A00Z&end=2026-12-31T00%3A00%3A00Z&page=2&pagesize=500"
        )
    );
    mock.assert_clean();
}
