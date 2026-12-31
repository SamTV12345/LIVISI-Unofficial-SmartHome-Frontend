use super::*;

#[tokio::test]
async fn the_refresh_is_saved_as_a_snapshot_and_restored_without_the_shc() {
    let gateway = Gateway::start().await;
    // The snapshot is taken by a handler of the ConfigRefreshed event.
    gateway
        .eventually("/events/deliveries?status=done", |d| {
            d.as_array().is_some_and(|a| {
                a.iter().any(|e| {
                    e["handler"]
                        .as_str()
                        .is_some_and(|h| h.contains("snapshot"))
                })
            })
        })
        .await;
    let before = assert_ok(gateway.get("/api/all").await);
    let (mock, schema) = gateway.stop().await;
    mock.clear_requests();

    let restored = Gateway::start_with(Options {
        args: Args {
            file: None,
            restore: true,
        },
        schema: Some(schema),
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    let after = assert_ok(restored.get("/api/all").await);
    assert_eq!(before["devices"], after["devices"]);
    assert_eq!(before["locations"], after["locations"]);
    // Restoring talks only to the database, not to the controller's REST API.
    let rest: Vec<_> = restored
        .mock
        .requests()
        .into_iter()
        // The gateway from before may still take over the last records of the controller.
        .filter(|r| !["/events", "/auth/token", "/data/capability"].contains(&r.path.as_str()))
        .collect();
    assert!(rest.is_empty(), "{rest:?}");
}

#[tokio::test]
async fn restoring_without_a_snapshot_leaves_the_registry_empty() {
    let gateway = Gateway::start_with(Options {
        args: Args {
            file: None,
            restore: true,
        },
        ..Options::default()
    })
    .await;
    assert_eq!(gateway.status_of("/health/ready").await, 503);
}
