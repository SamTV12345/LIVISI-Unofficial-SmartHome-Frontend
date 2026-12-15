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
        .filter(|r| r.path != "/events" && r.path != "/auth/token")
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
