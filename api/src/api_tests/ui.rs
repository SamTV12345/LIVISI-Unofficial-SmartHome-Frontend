use super::*;

#[tokio::test]
async fn the_root_and_ui_redirect_to_the_embedded_ui() {
    let gateway = Gateway::start().await;
    for path in ["/", "/ui"] {
        let response = gateway.http.get(gateway.url(path)).send().await.unwrap();
        assert_eq!(response.status(), 307, "{path}");
        assert_eq!(response.headers()["location"], "/ui/");
    }
}

#[tokio::test]
async fn the_ui_is_served_with_the_right_content_types() {
    let gateway = Gateway::start().await;
    let index = gateway.http.get(gateway.url("/ui/")).send().await.unwrap();
    assert_eq!(index.status(), 200);
    assert!(
        index.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    // A client side route falls back to the index.
    let route = gateway
        .http
        .get(gateway.url("/ui/settings/events"))
        .send()
        .await
        .unwrap();
    assert_eq!(route.status(), 200);
    assert!(
        route.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    // A missing file is a 404, not the index.
    assert_eq!(gateway.status_of("/ui/missing.js").await, 404);
    // A static asset is served with its own content type, not the index.
    let icon = gateway
        .http
        .get(gateway.url("/ui/apple-touch-icon.png"))
        .send()
        .await
        .unwrap();
    assert_eq!(icon.status(), 200);
    assert_eq!(icon.headers()["content-type"], "image/png");
    let manifest = gateway
        .http
        .get(gateway.url("/ui/manifest.webmanifest"))
        .send()
        .await
        .unwrap();
    assert_eq!(manifest.status(), 200);
    assert_eq!(manifest.headers()["content-type"], "application/manifest+json");
}

#[tokio::test]
async fn path_tricks_do_not_leave_the_embedded_ui() {
    let gateway = Gateway::start().await;
    for path in [
        "/ui/..%2f..%2fCargo.toml",
        "/ui/../../Cargo.toml",
        "/ui/%2e%2e/%2e%2e/etc/passwd",
    ] {
        let response = gateway.http.get(gateway.url(path)).send().await.unwrap();
        let status = response.status().as_u16();
        let body = response.text().await.unwrap();
        assert!(
            !body.contains("[package]") && !body.contains("root:"),
            "{path} leaked: {body}"
        );
        assert!(
            status == 200 || status == 404 || status == 400,
            "{path}: {status}"
        );
    }
}

#[tokio::test]
async fn images_and_resources_come_from_the_shc_and_are_cached() {
    let gateway = Gateway::start().await;
    let first = gateway
        .http
        .get(gateway.url("/images/devices/wds.svg"))
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), 200);
    assert_eq!(first.headers()["content-type"], "image/svg+xml");
    let body = first.text().await.unwrap();
    assert!(body.contains("/images/devices/wds.svg"), "{body}");

    let second = gateway
        .http
        .get(gateway.url("/images/devices/wds.svg"))
        .send()
        .await
        .unwrap();
    assert_eq!(second.text().await.unwrap(), body);
    assert_eq!(
        gateway
            .mock
            .requests_to("GET", "/images/devices/wds.svg")
            .len(),
        1,
        "the second answer comes from the cache"
    );

    assert_eq!(gateway.status_of("/resources/icons/x.svg").await, 200);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn binary_assets_keep_their_bytes_through_the_proxy_and_the_cache() {
    let gateway = Gateway::start().await;
    for _ in 0..2 {
        let response = gateway
            .http
            .get(gateway.url("/images/devices/wds.png"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "image/png");
        assert_eq!(
            response.bytes().await.unwrap().as_ref(),
            livisi_shc_mock::MOCK_PNG
        );
    }
    assert_eq!(
        gateway
            .mock
            .requests_to("GET", "/images/devices/wds.png")
            .len(),
        1,
        "the second answer comes from the cache"
    );
}

#[tokio::test]
async fn images_are_a_502_when_the_shc_cannot_be_reached() {
    let mut gateway = Gateway::start().await;
    gateway.mock.shutdown();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(gateway.status_of("/images/never/seen.svg").await, 502);
}

#[tokio::test]
async fn what_the_shc_does_not_have_is_not_kept() {
    let gateway = Gateway::start().await;
    let path = "/images/devices/new.svg";
    for (status, answer) in [(404, 404), (500, 502)] {
        gateway.mock.fail("GET", path, status, json!({}), Some(1));
        assert_eq!(gateway.status_of(path).await, answer);
    }
    assert_eq!(gateway.status_of(path).await, 200, "there it is after all");

    // Other names for the same file do not even reach the SHC.
    gateway.mock.clear_requests();
    for other in ["new.svg%3F1", "new.svg%231", "%256eew.svg"] {
        let other = format!("/images/devices/{other}");
        assert_eq!(gateway.status_of(&other).await, 400, "{other}");
    }
    // The history may still be reading the controller's records, and the watchdog looks by itself.
    let by_itself = ["/data/capability", "/device/states"];
    let asked = gateway.mock.requests();
    assert!(asked.iter().all(|request| by_itself.contains(&request.path.as_str())));
}

fn plugin(id: &str, version: &str, product: &str, title: &str) -> Value {
    json!({
        "id": id,
        "type": "device",
        "version": version,
        "localization": {"de": {"TitleTag": title, "BodyTag": "{DeviceName} meldet sich"}},
        "content": format!(
            "a.default={{productType:\"{product}\"}};b={{Messages:{{Ping:{{Title:\"TitleTag\",Body:\"BodyTag\",Actions:[]}}}}}};"
        ),
    })
}

#[tokio::test]
async fn the_message_texts_come_from_the_plugins_of_the_shc_and_are_kept_until_their_hash_changes()
{
    let gateway = Gateway::start().await;
    gateway
        .mock
        .set_plugins(vec![plugin("Lamps.RWE", "2.0.1", "Lamps.RWE", "Hallo")]);

    let first = assert_ok(gateway.get("/message-templates").await);
    assert_eq!(first["templates"]["Lamps.RWE-Ping"]["title"]["de"], "Hallo");
    assert_eq!(
        first["templates"]["Lamps.RWE-Ping"]["body"]["de"],
        "{DeviceName} meldet sich"
    );

    gateway.mock.clear_requests();
    assert_ok(gateway.get("/message-templates").await);
    assert!(
        gateway
            .mock
            .requests()
            .iter()
            .all(|request| !request.path.contains("@bundle")),
        "an unchanged hash does not load the plugins again"
    );

    gateway
        .mock
        .set_plugins(vec![plugin("Lamps.RWE", "2.0.2", "Lamps.RWE", "Neu")]);
    let changed = assert_ok(gateway.get("/message-templates").await);
    assert_eq!(changed["templates"]["Lamps.RWE-Ping"]["title"]["de"], "Neu");
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn the_message_texts_stay_available_when_the_plugins_cannot_be_reached_any_more() {
    let mut gateway = Gateway::start().await;
    gateway
        .mock
        .set_plugins(vec![plugin("Lamps.RWE", "2.0.1", "Lamps.RWE", "Hallo")]);
    assert_ok(gateway.get("/message-templates").await);

    gateway.mock.shutdown();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let (status, texts) = gateway.get("/message-templates").await;
    assert_eq!(status, 200, "{texts}");
    assert_eq!(texts["templates"]["Lamps.RWE-Ping"]["title"]["de"], "Hallo");
}

#[tokio::test]
async fn without_plugins_and_without_a_stored_copy_the_message_texts_are_a_502() {
    let mut gateway = Gateway::start().await;
    gateway.mock.shutdown();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(gateway.status_of("/message-templates").await, 502);
}

#[tokio::test]
async fn the_message_texts_survive_a_restart_of_the_gateway_in_the_database() {
    let gateway = Gateway::start().await;
    gateway
        .mock
        .set_plugins(vec![plugin("Lamps.RWE", "2.0.1", "Lamps.RWE", "Hallo")]);
    assert_ok(gateway.get("/message-templates").await);
    let (mock, schema) = gateway.stop().await;
    // The plugins are gone from the SHC.
    mock.set_plugins(Vec::new());

    let restarted = Gateway::start_with(Options {
        schema: Some(schema),
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    let texts = assert_ok(restarted.get("/message-templates").await);
    assert_eq!(texts["templates"]["Lamps.RWE-Ping"]["title"]["de"], "Hallo");
}

#[tokio::test]
async fn images_stay_in_the_database_and_are_not_fetched_from_the_shc_again_after_a_restart() {
    let gateway = Gateway::start().await;
    let fetched = gateway
        .http
        .get(gateway.url("/images/devices/wds.png"))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let (mock, schema) = gateway.stop().await;
    mock.clear_requests();

    let restarted = Gateway::start_with(Options {
        schema: Some(schema),
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    let again = restarted
        .http
        .get(restarted.url("/images/devices/wds.png"))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(again, fetched);
    assert!(
        restarted
            .mock
            .requests_to("GET", "/images/devices/wds.png")
            .is_empty(),
        "the file comes from the database"
    );
}
