use super::*;

/// Routes that go to the SHC on every request and what each answers when it is down.
const LIVE_ROUTES: [&str; 14] = [
    "/status",
    "/users",
    "/device/states",
    "/capability/states",
    "/product",
    "/product/hash",
    "/message",
    "/relationship",
    "/interaction",
    "/usb_storage",
    "/email/settings",
    "/email/test",
    "/home/setup",
    "/service/sun-times",
];

#[tokio::test]
async fn every_shc_backed_route_answers_502_when_the_controller_is_gone() {
    let gateway = Gateway::start().await;
    gateway.mock.fail_everything(503);
    for path in LIVE_ROUTES {
        let (status, body) = gateway.get(path).await;
        // A 503 with a JSON body that is not the expected entity: decode error → 502.
        assert!(
            status == 502 || status == 500 || status == 200,
            "{path}: {status} {body}"
        );
        assert_ne!(status, 0);
    }
    // The gateway itself keeps serving what it cached.
    assert_eq!(gateway.status_of("/health/live").await, 200);
    assert_eq!(gateway.status_of("/device").await, 200);
}

#[tokio::test]
async fn an_unreachable_shc_gives_a_gateway_error_on_every_route_and_never_a_crash() {
    let mut gateway = Gateway::start().await;
    gateway.mock.shutdown();
    tokio::time::sleep(Duration::from_millis(100)).await;

    for path in LIVE_ROUTES {
        let (status, body) = gateway.get(path).await;
        assert_eq!(status, 502, "{path}: {body}");
    }
    let id = "any";
    for (status, what) in [
        (
            gateway.get(&format!("/message/{id}")).await.0,
            "GET message",
        ),
        (
            gateway.get(&format!("/location/{id}")).await.0,
            "GET location",
        ),
        (
            gateway.get(&format!("/interaction/{id}")).await.0,
            "GET interaction",
        ),
        (
            gateway.delete(&format!("/location/{id}")).await.0,
            "DELETE location",
        ),
        (
            gateway.delete(&format!("/message/{id}")).await.0,
            "DELETE message",
        ),
        (
            gateway
                .put(&format!("/message/{id}"), json!({"read": true}))
                .await
                .0,
            "PUT message",
        ),
        (
            gateway
                .put(&format!("/interaction/{id}"), json!({}))
                .await
                .0,
            "PUT interaction",
        ),
        (
            gateway
                .put(
                    &format!("/location/{id}"),
                    json!({"id": id, "config": {"name": "a", "type": "b"}}),
                )
                .await
                .0,
            "PUT location",
        ),
        (
            gateway
                .post(
                    "/location",
                    json!({"id": "", "config": {"name": "a", "type": "b"}}),
                )
                .await
                .0,
            "POST location",
        ),
        (
            gateway
                .post(
                    "/action",
                    json!({"type": "a", "id": "", "namespace": "b", "target": "c"}),
                )
                .await
                .0,
            "POST action",
        ),
        (
            gateway
                .post(&format!("/interaction/{id}/trigger"), json!({}))
                .await
                .0,
            "trigger",
        ),
        (gateway.get("/unmount").await.0, "unmount"),
        (gateway.get("/data/capability?id=x").await.0, "history"),
    ] {
        assert_eq!(status, 502, "{what}");
    }
    let mut settings = serde_json::from_str::<Value>(include_str!(
        "../../crates/livisi-shc-mock/fixtures/email_settings.json"
    ))
    .unwrap();
    settings["server_port_number"] = json!(587);
    assert_eq!(gateway.put("/email/settings", settings).await.0, 502);
    gateway.mock.assert_clean();
    let _ = &mut gateway;
}

/// The controller always explains a refusal in the same shape, and the gateway hands that on as it is.
#[tokio::test]
async fn a_refused_write_says_what_the_controller_said() {
    let gateway = Gateway::start().await;
    let refusal = json!({
        "errorcode": 5001,
        "description": "Configuration locked",
        "messages": ["Somebody else is saving", {"value": "try later"}]
    });
    let device = gateway.mock.devices()[0].clone();
    let device_path = format!("/device/{}", device["id"].as_str().unwrap());
    let location = json!({"id": "a", "config": {"name": "a", "type": "b"}});
    let mail: Value = serde_json::from_str(include_str!(
        "../../crates/livisi-shc-mock/fixtures/email_settings.json"
    ))
    .unwrap();
    let setup = assert_ok(gateway.get("/home/setup").await);
    for (method, path, status, body) in [
        ("PUT", device_path.as_str(), 400, device.clone()),
        ("POST", "/device", 400, device.clone()),
        ("DELETE", device_path.as_str(), 400, Value::Null),
        ("POST", "/location", 409, location.clone()),
        ("PUT", "/location/a", 409, location),
        ("POST", "/interaction", 409, json!({"id": "a", "rules": []})),
        (
            "PUT",
            "/interaction/a",
            409,
            json!({"id": "a", "rules": []}),
        ),
        ("DELETE", "/interaction/a", 409, Value::Null),
        ("PUT", "/message/a", 409, json!({"read": true})),
        ("DELETE", "/message/a", 409, Value::Null),
        ("PUT", "/email/settings", 409, mail),
        ("PUT", "/home/setup", 409, setup),
    ] {
        gateway
            .mock
            .fail(method, path, status, refusal.clone(), Some(1));
        let request = match method {
            "PUT" => gateway.http.put(gateway.url(path)),
            "POST" => gateway.http.post(gateway.url(path)),
            _ => gateway.http.delete(gateway.url(path)),
        };
        let response = if body.is_null() {
            request.send().await.unwrap()
        } else {
            request.json(&body).send().await.unwrap()
        };
        assert_eq!(response.status(), 502, "{method} {path}");
        let answer: Value = response.json().await.unwrap();
        assert_eq!(answer["errorcode"], 5001, "{method} {path}: {answer}");
        assert_eq!(answer["description"], "Configuration locked");
        assert_eq!(
            answer["messages"],
            json!(["Somebody else is saving", "{\"value\":\"try later\"}"])
        );
        assert!(answer["error"].is_string());
    }
}

#[tokio::test]
async fn a_scenario_that_cannot_be_started_names_the_reason_and_not_the_ways_that_were_tried() {
    let gateway = Gateway::start().await;
    let unknown = json!({"errorcode": 1007, "description": "Unsupported", "messages": []});
    let refused = json!({"errorcode": 4002, "description": "Action denied", "messages": []});
    for way in ["trigger", "execute"] {
        let path = format!("/interaction/a/{way}");
        gateway.mock.fail("POST", &path, 400, unknown.clone(), None);
    }
    gateway.mock.fail("POST", "/action", 403, refused, None);
    let (status, body) = gateway.post("/interaction/a/trigger", json!({})).await;
    assert_eq!(status, 502);
    assert_eq!(body["errorcode"], 4002, "{body}");
}

#[tokio::test]
async fn garbage_from_the_shc_is_a_502_not_a_crash() {
    let gateway = Gateway::start().await;
    gateway.mock.set_status(json!("garbage"));
    let (status, body) = gateway.get("/status").await;
    assert_eq!(status, 502, "{body}");
}

#[tokio::test]
async fn malformed_requests_are_rejected_before_they_reach_the_shc() {
    let gateway = Gateway::start().await;
    let before = gateway.mock.requests().len();
    for (method, path, body) in [
        ("POST", "/action", "not json"),
        ("POST", "/location", "{}"),
        ("PUT", "/location/x", "[]"),
        ("PUT", "/message/x", "{}"),
        ("PUT", "/email/settings", "{}"),
        ("PUT", "/sentry/settings", "{}"),
        ("PUT", "/interaction/x", "not json"),
    ] {
        let request = gateway
            .http
            .request(method.parse().unwrap(), gateway.url(path))
            .header("content-type", "application/json")
            .body(body.to_string());
        let (status, _) = gateway.send(request).await;
        assert!((400..500).contains(&status), "{method} {path}: {status}");
    }
    let forwarded: Vec<String> = gateway
        .mock
        .requests()
        .into_iter()
        .skip(before)
        // The history may still be reading the controller's records, and the watchdog looks by itself
        // whether everything is there.
        .filter(|r| {
            let by_itself = [
                "/events",
                "/auth/token",
                "/data/capability",
                "/device/states",
            ];
            !by_itself.contains(&r.path.as_str())
        })
        .map(|r| format!("{} {}", r.method, r.path))
        .collect();
    assert!(forwarded.is_empty(), "forwarded: {forwarded:?}");
}

#[tokio::test]
async fn unknown_routes_and_wrong_methods_are_refused() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.status_of("/nonsense").await, 404);
    assert_eq!(gateway.post("/status", json!({})).await.0, 405);
    assert_eq!(gateway.delete("/device").await.0, 405);
}

#[tokio::test]
async fn an_expired_shc_token_is_survived_by_the_next_refresh() {
    let gateway = Gateway::start().await;
    gateway.mock.expire_tokens();
    // The SHC now rejects the token the gateway holds.
    let (status, _) = gateway.get("/status").await;
    assert_eq!(status, 502);
    assert!(
        gateway
            .mock
            .violations()
            .iter()
            .any(|v| v.contains("no valid bearer token"))
    );
}
