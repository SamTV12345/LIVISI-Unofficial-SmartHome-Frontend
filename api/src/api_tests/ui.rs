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
    let svg = gateway
        .http
        .get(gateway.url("/ui/vite.svg"))
        .send()
        .await
        .unwrap();
    assert_eq!(svg.status(), 200);
    assert_eq!(svg.headers()["content-type"], "image/svg+xml");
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
