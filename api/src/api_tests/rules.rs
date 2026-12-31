use axum::Router;
use axum::extract::Request;
use axum::routing::get;

use super::*;

const PLUG: &str = "3ab75667305a4db88fa62c3944fda20a";

/// Answers every GET with the same text.
async fn source(answer: String) -> String {
    let app = Router::new().fallback(get(move |_: Request| async move { answer }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

fn rule(trigger: Value) -> Value {
    json!({
        "id": "r", "name": "Frost", "enabled": true, "trigger": trigger,
        "actions": [{"kind": "switch", "device": PLUG, "on": false}], "afterwards": []
    })
}

fn switched(gateway: &Gateway) -> usize {
    gateway.mock.requests_to("POST", "/action").len()
}

async fn acts(gateway: &Gateway, trigger: Value) {
    assert_ok(gateway.put("/rules/r", rule(trigger.clone())).await);
    let list = gateway
        .eventually("/rules", |list| !list["rules"][0]["actedAt"].is_null())
        .await;
    assert_eq!(list["rules"][0]["holds"], true, "{trigger}");
    assert_eq!(list["rules"][0]["error"], Value::Null);
    assert_eq!(switched(gateway), 1);
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn frost_outside_switches_a_plug() {
    let weather =
        json!({"current": {"temperature_2m": -3.5, "precipitation": 0.0, "wind_gusts_10m": 12.0}});
    let gateway = Gateway::start_with(Options {
        weather_url: Some(source(weather.to_string()).await),
        ..Options::default()
    })
    .await;
    let frost = json!({"kind": "weather", "value": "temperature", "above": false, "limit": 0.0});
    acts(&gateway, frost).await;
}

#[tokio::test]
async fn cheap_power_switches_a_plug() {
    let now = chrono::Utc::now().timestamp();
    let prices = json!({"unix_seconds": [now - 900, now + 900], "price": [12.0, null]});
    let gateway = Gateway::start_with(Options {
        prices_url: Some(source(prices.to_string()).await),
        ..Options::default()
    })
    .await;
    acts(&gateway, json!({"kind": "price_below", "cents": 2.0})).await;
}

#[tokio::test]
async fn an_event_of_the_calendar_switches_a_plug() {
    let time = |hours| {
        (chrono::Utc::now() + chrono::Duration::hours(hours))
            .format("%Y%m%dT%H%M%SZ")
            .to_string()
    };
    let calendar = source(format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Urlaub\r\nDTSTART:{}\r\nDTEND:{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        time(-1),
        time(1)
    ))
    .await;
    let gateway = Gateway::start().await;
    let sources = json!({"calendar": calendar, "price_zone": "DE-LU"});
    assert_eq!(gateway.put("/rules/sources", sources).await.0, 204);
    acts(&gateway, json!({"kind": "calendar", "text": "urlaub"})).await;
}

#[tokio::test]
async fn a_webhook_needs_its_secret_but_no_login() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;
    let login = |request: reqwest::RequestBuilder| request.basic_auth("sam", Some("geheim"));
    let hook = rule(json!({"kind": "webhook", "secret": "mine"}));
    let put = gateway.http.put(gateway.url("/rules/r")).json(&hook);
    assert_eq!(gateway.send(put.try_clone().unwrap()).await.0, 401);
    let made = assert_ok(gateway.send(login(put)).await);
    let secret = made["trigger"]["secret"].as_str().unwrap();
    assert_eq!(secret.len(), 48);

    assert_eq!(gateway.post("/hooks/mine", json!({})).await.0, 404);
    assert_eq!(switched(&gateway), 0);
    let path = format!("/hooks/{secret}");
    assert_eq!(gateway.post(&path, json!({})).await.0, 204);
    assert_eq!(switched(&gateway), 1);
    assert_eq!(gateway.get(&path).await.0, 405, "a preview must not run it");

    gateway.mock.fail("POST", "/action", 500, json!({}), None);
    assert_eq!(gateway.post(&path, json!({})).await.0, 502);
}

#[tokio::test]
async fn rules_are_checked_kept_tried_out_and_removed() {
    let gateway = Gateway::start().await;
    let mut wrong = rule(json!({"kind": "cheapest_hours", "hours": 0}));
    assert_eq!(gateway.put("/rules/r", wrong.clone()).await.0, 400);
    wrong["trigger"]["hours"] = json!(3);
    wrong["actions"] = json!([]);
    assert_eq!(gateway.put("/rules/r", wrong).await.0, 400);

    let good = rule(json!({"kind": "cheapest_hours", "hours": 3}));
    assert_ok(gateway.put("/rules/r", good.clone()).await);
    let (mock, schema) = gateway.stop().await;
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        schema: Some(schema),
        ..Options::default()
    })
    .await;
    let list = gateway
        .eventually("/rules", |list| list["problems"] != json!([]))
        .await;
    assert_eq!(list["rules"][0]["rule"], good);
    assert_eq!(list["rules"][0]["holds"], Value::Null);

    assert_eq!(gateway.post("/rules/r/run", json!({})).await.0, 204);
    assert_eq!(switched(&gateway), 1);
    assert_eq!(gateway.delete("/rules/r").await.0, 204);
    assert_eq!(gateway.delete("/rules/r").await.0, 404);
}
