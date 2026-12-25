use super::*;
use livisi_sentry::domain::{NotificationProviderConfig, WebhookProviderConfig};

const DEVICE: &str = "3ab75667305a4db88fa62c3944fda20a";

/// A webhook that answers `status` to everything and counts its calls.
async fn webhook(
    status: u16,
) -> (
    String,
    std::sync::Arc<std::sync::atomic::AtomicUsize>,
    JoinHandle<()>,
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/hook", listener.local_addr().unwrap());
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    let task = tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let counter = counter.clone();
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 16384];
                let _ = stream.read(&mut buffer).await;
                counter.fetch_add(1, Ordering::SeqCst);
                let reply = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
                let _ = stream.write_all(reply.as_bytes()).await;
            });
        }
    });
    (url, calls, task)
}

fn settings(url: &str) -> Value {
    json!({
        "enabled": true,
        "monitored_device_ids": [],
        "provider": {"kind": "webhook", "url": url, "bearer_token": "secret"}
    })
}

#[tokio::test]
async fn an_idle_bus_reports_zero_for_every_status() {
    let gateway = Gateway::start().await;
    let stats = assert_ok(gateway.get("/events/stats").await);
    for status in ["pending", "processing", "done", "failed", "dead"] {
        assert!(stats.get(status).is_some(), "stats lack {status}: {stats}");
    }
}

#[tokio::test]
async fn deliveries_can_be_filtered_limited_and_are_validated() {
    let gateway = Gateway::start().await;
    // The startup refresh announced itself; wait until the bus has handled it.
    gateway
        .eventually("/events/deliveries", |d| {
            d.as_array().is_some_and(|a| !a.is_empty())
        })
        .await;
    let all = assert_ok(gateway.get("/events/deliveries").await);
    let first = &all[0];
    for key in [
        "eventSeq",
        "eventType",
        "handler",
        "status",
        "attempts",
        "occurredAt",
        "payload",
    ] {
        assert!(first.get(key).is_some(), "delivery lacks {key}: {first}");
    }
    let limited = assert_ok(gateway.get("/events/deliveries?limit=1").await);
    assert_eq!(limited.as_array().unwrap().len(), 1);
    let delivered = assert_ok(gateway.get("/events/deliveries?status=done").await);
    assert!(
        delivered
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["status"] == "done")
    );
    let (status, body) = gateway.get("/events/deliveries?status=bogus").await;
    assert_eq!(status, 400, "{body}");
    // out-of-range limits are clamped instead of rejected
    assert_eq!(gateway.status_of("/events/deliveries?limit=0").await, 200);
    assert_eq!(
        gateway.status_of("/events/deliveries?limit=100000").await,
        200
    );
}

#[tokio::test]
async fn a_failing_webhook_shows_up_as_failed_and_can_be_retried() {
    let (url, calls, _server) = webhook(500).await;
    let gateway = Gateway::start().await;
    assert_ok(gateway.put("/sentry/settings", settings(&url)).await);
    for _ in 0..100 {
        if gateway.mock.sockets_open() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    gateway.mock.push_event(json!({
        "type": "StateChanged", "namespace": "core.RWE", "desc": "/d",
        "source": format!("/device/{DEVICE}"), "timestamp": "2026-12-15T10:00:00.000Z",
        "properties": {"isBatteryLow": true}
    }));
    let failed = gateway
        .eventually("/events/deliveries?status=failed", |d| {
            d.as_array().is_some_and(|a| !a.is_empty())
        })
        .await;
    let delivery = &failed[0];
    assert!(delivery["lastError"].is_string(), "{delivery}");
    assert!(delivery["attempts"].as_i64().unwrap() >= 1);
    assert!(calls.load(std::sync::atomic::Ordering::SeqCst) >= 1);
    let stats = assert_ok(gateway.get("/events/stats").await);
    assert!(stats["failed"].as_i64().unwrap() >= 1, "{stats}");

    let path = format!(
        "/events/deliveries/{}/{}/retry",
        delivery["eventSeq"],
        delivery["handler"].as_str().unwrap()
    );
    let (status, _) = gateway.post(&path, json!({})).await;
    assert_eq!(status, 204);
}

#[tokio::test]
async fn retrying_something_that_is_not_failed_is_a_404() {
    let gateway = Gateway::start().await;
    let delivered = gateway
        .eventually("/events/deliveries?status=done", |d| {
            d.as_array().is_some_and(|a| !a.is_empty())
        })
        .await;
    let d = &delivered[0];
    let path = format!(
        "/events/deliveries/{}/{}/retry",
        d["eventSeq"],
        d["handler"].as_str().unwrap()
    );
    assert_eq!(gateway.post(&path, json!({})).await.0, 404);
    assert_eq!(
        gateway
            .post("/events/deliveries/999999/nobody/retry", json!({}))
            .await
            .0,
        404
    );
    assert_eq!(
        gateway
            .post("/events/deliveries/abc/x/retry", json!({}))
            .await
            .0,
        400
    );
}

// ---- sentry settings ---------------------------------------------------

#[tokio::test]
async fn sentry_settings_are_saved_and_read_back() {
    let gateway = Gateway::start().await;
    let initial = assert_ok(gateway.get("/sentry/settings").await);
    assert_eq!(initial["enabled"], false);
    let saved = assert_ok(
        gateway
            .put("/sentry/settings", settings("http://127.0.0.1:9/hook"))
            .await,
    );
    assert_eq!(saved["enabled"], true);
    let read = assert_ok(gateway.get("/sentry/settings").await);
    assert_eq!(read["provider"]["kind"], "webhook");
    assert_eq!(read["provider"]["url"], "http://127.0.0.1:9/hook");
}

#[tokio::test]
async fn invalid_sentry_settings_are_refused_with_the_reason() {
    let gateway = Gateway::start().await;
    for provider in [
        json!({"kind": "webhook", "url": "", "bearer_token": "x"}),
        json!({"kind": "telegram", "bot_token": "", "chat_id": "", "message_thread_id": null}),
    ] {
        let (status, body) = gateway
            .put(
                "/sentry/settings",
                json!({"enabled": true, "monitored_device_ids": [], "provider": provider}),
            )
            .await;
        assert_eq!(status, 400, "{body}");
        assert!(body["error"].is_string(), "{body}");
    }
    // disabled settings need no valid provider
    let (status, _) = gateway
        .put("/sentry/settings", json!({"enabled": false, "monitored_device_ids": [], "provider": {"kind": "webhook", "url": "", "bearer_token": ""}}))
        .await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn the_test_notification_reaches_the_configured_webhook() {
    let (url, calls, _server) = webhook(200).await;
    let gateway = Gateway::start().await;
    assert_ok(gateway.put("/sentry/settings", settings(&url)).await);
    let (status, body) = gateway.post("/sentry/test", json!({})).await;
    assert_eq!((status, body["result"].as_str()), (200, Some("sent")));
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[tokio::test]
async fn the_test_notification_reports_a_webhook_that_refuses() {
    let (url, _, _server) = webhook(500).await;
    let gateway = Gateway::start().await;
    assert_ok(gateway.put("/sentry/settings", settings(&url)).await);
    let (status, body) = gateway.post("/sentry/test", json!({})).await;
    assert_eq!(status, 400, "{body}");
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn the_test_notification_needs_settings() {
    let gateway = Gateway::start().await;
    let (status, _) = gateway.post("/sentry/test", json!({})).await;
    assert_eq!(status, 400);
}

#[allow(dead_code)]
fn _types(_: NotificationProviderConfig, _: WebhookProviderConfig) {}

#[tokio::test]
async fn uploaded_device_keys_are_kept_listed_without_keys_and_exported_as_the_file() {
    let gateway = Gateway::start().await;
    let list = "SGTIN,SerialNo,Key\nAAA,111,key-one\nBBB,222,key-two\n";
    let upload = |body: &str| {
        gateway
            .http
            .put(gateway.url("/device-keys"))
            .body(body.to_string())
    };

    assert_eq!(assert_ok(gateway.send(upload(list)).await)["stored"], 2);
    // A second upload changes the key of a device it names and leaves the others alone.
    let update = "SGTIN,SerialNo,Key\nAAA,111,key-new\n";
    assert_eq!(assert_ok(gateway.send(upload(update)).await)["stored"], 1);

    let listed = assert_ok(gateway.get("/device-keys").await);
    assert_eq!(listed["devices"].as_array().unwrap().len(), 2);
    assert!(
        !listed.to_string().contains("key-"),
        "the list shows a key: {listed}"
    );

    let (_, exported) = gateway.get("/device-keys/export").await;
    let exported = exported.as_str().unwrap().to_string();
    assert!(exported.contains("AAA,111,key-new") && exported.contains("BBB,222,key-two"));
    assert!(!exported.contains("key-one"));
}

#[tokio::test]
async fn an_uploaded_key_is_shown_with_its_device_and_the_others_are_reported_missing() {
    let gateway = Gateway::start().await;
    let before = assert_ok(gateway.get("/device-keys").await);
    // The plugs, radiator thermostats, the wall switch, the shutter and the sensors; nothing that only the SHC made up.
    assert_eq!(before["missing"].as_array().unwrap().len(), 10);

    let list = "SGTIN,SerialNo,Key\nAAA,914130000702,key-one\nBBB,222,key-two\n";
    let request = gateway.http.put(gateway.url("/device-keys")).body(list);
    assert_ok(gateway.send(request).await);

    let after = assert_ok(gateway.get("/device-keys").await);
    assert_eq!(after["homeKnown"], true);
    let key = |serial: &str| {
        let keys = after["devices"].as_array().unwrap().iter();
        keys.clone().find(|key| key["serialNo"] == serial).unwrap()
    };
    assert_eq!(key("914130000702")["device"]["name"], "Wandsender");
    assert_eq!(key("222")["device"], Value::Null);
    let missing = after["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 9);
    assert!(missing.iter().all(|device| device["type"] != "WSC2"));
}

#[tokio::test]
async fn a_broken_device_key_list_is_refused_and_stores_nothing() {
    let gateway = Gateway::start().await;
    let (status, _) = gateway
        .send(
            gateway
                .http
                .put(gateway.url("/device-keys"))
                .body("SGTIN,SerialNo,Key\nAAA,111,k\nBBB,222\n"),
        )
        .await;
    assert_eq!(status, 400);
    assert_eq!(
        assert_ok(gateway.get("/device-keys").await)["devices"],
        json!([])
    );
}

#[tokio::test]
async fn device_keys_need_a_login_when_the_gateway_has_one() {
    let gateway = Gateway::start_with(Options {
        auth: basic("user", "pass"),
        ..Options::default()
    })
    .await;
    assert_eq!(gateway.status_of("/device-keys").await, 401);
    assert_eq!(gateway.status_of("/device-keys/export").await, 401);
}
