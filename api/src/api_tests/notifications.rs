use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

const WINDOW: &str = "/notifications/messages/window";

/// Stands in for the push service and the SMS provider; gives its address and what it got.
async fn receiver(status: u16, answer: &'static str) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/in", listener.local_addr().unwrap());
    let got = Arc::new(Mutex::new(Vec::new()));
    let seen = got.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut buffer = vec![0; 16384];
            let mut read = stream.read(&mut buffer).await.unwrap_or(0);
            // The head and the body may come one after the other.
            while let Ok(Ok(more)) =
                tokio::time::timeout(Duration::from_millis(100), stream.read(&mut buffer[read..]))
                    .await
                && more > 0
            {
                read += more;
            }
            let request = String::from_utf8_lossy(&buffer[..read]).into_owned();
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let _ = stream.write_all(reply.as_bytes()).await;
            seen.lock().unwrap().push(request);
        }
    });
    (url, got)
}

async fn until(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

fn phone(endpoint: &str) -> Value {
    json!({
        "name": "Chrome",
        "endpoint": endpoint,
        "p256dh": "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        "auth": "BTBZMqHH6r4Tts7J_aSIgg"
    })
}

fn message(capability: &str) -> Value {
    json!({
        "id": "", "name": "Fenster", "text": "Ein Fenster ist offen", "enabled": true,
        "trigger": {"capability": capability, "property": "isOpen", "operator": "Equal", "value": true},
        "push": true, "sms": true, "pause_seconds": 0
    })
}

/// A contact of the mock and whether it is open.
async fn contact(gateway: &Gateway) -> (String, bool) {
    let states = assert_ok(gateway.get("/capability/states").await);
    let state = states
        .as_array()
        .unwrap()
        .iter()
        .find(|state| state["state"].get("isOpen").is_some())
        .expect("a contact");
    let open = &state["state"]["isOpen"];
    (
        state["id"].as_str().unwrap().to_owned(),
        open.get("value").unwrap_or(open) == &json!(true),
    )
}

#[tokio::test]
async fn an_opened_window_reaches_the_phone_as_push_and_as_sms() {
    let (push_url, pushed) = receiver(201, "").await;
    let (sms_url, texted) = receiver(200, r#"{"success":"100"}"#).await;
    let gateway = Gateway::start_with(Options {
        sms_url: Some(sms_url),
        ..Options::default()
    })
    .await;
    let (capability, open) = contact(&gateway).await;

    assert_eq!(
        gateway
            .post("/notifications/push", phone(&push_url))
            .await
            .0,
        204
    );
    let account = json!({"api_key": "secret-key", "sender": "", "recipients": ["+49151234567"]});
    assert_eq!(gateway.put("/notifications/sms", account).await.0, 204);
    assert_eq!(gateway.put(WINDOW, message(&capability)).await.0, 204);

    gateway.wait_for_socket().await;
    let report = |is_open: bool| {
        gateway.mock.push_event(json!({
            "type": "StateChanged", "namespace": "CosipDevices.RWE", "source": format!("/capability/{capability}"),
            "timestamp": "2026-12-25T12:00:00.000Z", "properties": {"isOpen": is_open}
        }));
    };
    if open {
        report(false);
    }
    report(true);
    report(true);
    until("push and SMS", || {
        !pushed.lock().unwrap().is_empty() && !texted.lock().unwrap().is_empty()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    let pushed = pushed.lock().unwrap().clone();
    assert_eq!(pushed.len(), 1, "the window was opened once");
    let head = pushed[0].to_lowercase();
    assert!(
        head.contains("authorization: vapid t=") && head.contains("content-encoding: aes128gcm")
    );
    assert!(
        !pushed[0].contains("Fenster"),
        "the push service cannot read it"
    );
    let texted = texted.lock().unwrap().clone();
    assert_eq!(texted.len(), 1);
    assert!(texted[0].to_lowercase().contains("x-api-key: secret-key"));
    assert!(texted[0].contains("Fenster: Ein Fenster ist offen"));
}

#[tokio::test]
async fn secrets_stay_in_the_gateway() {
    let gateway = Gateway::start().await;
    let endpoint = "https://push.example/private";
    assert_eq!(
        gateway.post("/notifications/push", phone(endpoint)).await.0,
        204
    );
    let account = json!({"api_key": "secret-key", "sender": "Livisi", "recipients": []});
    gateway.put("/notifications/sms", account).await;

    let shown = assert_ok(gateway.get("/notifications").await);
    assert_eq!(shown["sms"]["has_api_key"], true);
    let text = shown.to_string();
    assert!(!text.contains("secret-key") && !text.contains(endpoint) && !text.contains("push_key"));

    let id = shown["push"]["devices"][0]["id"].as_str().unwrap();
    let forget = format!("/notifications/push/{id}");
    assert_eq!(gateway.delete(&forget).await.0, 204);
    assert_eq!(gateway.delete(&forget).await.0, 404);
}

#[tokio::test]
async fn a_test_says_what_is_wrong_and_forgets_a_phone_that_is_gone() {
    let (push_url, _) = receiver(410, "").await;
    let (sms_url, _) = receiver(200, r#"{"success":"900"}"#).await;
    let gateway = Gateway::start_with(Options {
        sms_url: Some(sms_url),
        ..Options::default()
    })
    .await;
    let test = |push: bool| json!({"title": "Test", "text": "Test", "push": push, "sms": !push});
    assert_eq!(gateway.post("/notifications/test", test(true)).await.0, 400);

    gateway.post("/notifications/push", phone(&push_url)).await;
    assert_eq!(gateway.post("/notifications/test", test(true)).await.0, 424);
    let shown = assert_ok(gateway.get("/notifications").await);
    assert_eq!(shown["push"]["devices"], json!([]));

    let account = json!({"api_key": "wrong", "sender": "", "recipients": ["+49151234567"]});
    gateway.put("/notifications/sms", account).await;
    let (status, answer) = gateway.post("/notifications/test", test(false)).await;
    assert_eq!(status, 424);
    assert!(answer["error"].as_str().unwrap().contains("API key"));
}

#[tokio::test]
async fn messages_are_kept_across_a_restart_and_checked() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.put(WINDOW, message("c")).await.0, 204);
    let mut nobody = message("c");
    nobody["push"] = json!(false);
    nobody["sms"] = json!(false);
    assert_eq!(gateway.put(WINDOW, nobody).await.0, 400);
    let key = assert_ok(gateway.get("/notifications").await)["push"]["public_key"].clone();

    let again = Gateway::start_with(Options {
        schema: Some(gateway.schema.clone()),
        ..Options::default()
    })
    .await;
    let kept = assert_ok(again.get("/notifications").await);
    assert_eq!(kept["messages"][0]["id"], "window");
    assert_eq!(
        kept["push"]["public_key"], key,
        "or every phone had to sign up again"
    );
    assert_eq!(again.delete(WINDOW).await.0, 204);
}

#[tokio::test]
async fn the_message_of_a_scenario_has_a_state_that_nobody_sees_and_goes_with_the_scenario() {
    let gateway = Gateway::start().await;
    let (status, signal) = gateway.post("/notifications/signals", json!({})).await;
    assert_eq!(status, 201, "{signal}");
    let device = signal["device"].as_str().unwrap();
    let capability = signal["capability"].as_str().unwrap();
    let all = assert_ok(gateway.get("/api/all").await);
    assert!(!all["devices"].to_string().contains(device));
    assert!(!all["capabilities"].to_string().contains(device));
    let devices = assert_ok(gateway.get("/device").await);
    assert!(
        devices.to_string().contains(device),
        "the controller has it"
    );

    let mut own = message(capability);
    own["scenario"] = json!("s");
    let path = format!("/notifications/messages/{device}");
    assert_eq!(gateway.put(&path, own).await.0, 204);

    // Its scenario is not saved yet, so saving another one leaves it alone.
    let scenarios = assert_ok(gateway.get("/interaction").await);
    let other = scenarios[0].clone();
    let other_path = format!("/interaction/{}", other["id"].as_str().unwrap());
    assert_ok(gateway.put(&other_path, other).await);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let kept = assert_ok(gateway.get("/notifications").await);
    assert_eq!(kept["messages"][0]["id"], device);

    // After a restart nobody knows that it was new.
    let again = Gateway::start_with(Options {
        schema: Some(gateway.schema.clone()),
        mock: Some(gateway.stop().await.0),
        ..Options::default()
    })
    .await;
    let scenario = json!({
        "id": "s", "name": "Alarm", "created": "2026-12-25T12:00:00Z", "modified": "2026-12-25T12:00:00Z", "freezeTime": 0,
        "rules": [{"id": "r", "triggers": [], "constraints": [], "actions": [{
            "type": "SwitchWithOffTimer", "namespace": "VariableActuator.RWE", "target": format!("/capability/{capability}"),
            "params": {"targetState": {"type": "Constant", "value": true}, "switchOffTimer": {"type": "Constant", "value": 10}}
        }]}]
    });
    let created = assert_ok(again.post("/interaction", scenario).await);
    let other = assert_ok(again.get("/interaction").await)[0].clone();
    let other_path = format!("/interaction/{}", other["id"].as_str().unwrap());
    assert_ok(again.put(&other_path, other).await);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let kept = assert_ok(again.get("/notifications").await);
    assert_eq!(
        kept["messages"][0]["id"], device,
        "the scenario still uses it"
    );

    let scenario = format!("/interaction/{}", created["id"].as_str().unwrap());
    assert!(again.delete(&scenario).await.0 < 300);
    let left = again
        .eventually("/notifications", |kept| kept["messages"] == json!([]))
        .await;
    assert_eq!(left["messages"], json!([]));
    let gone = |devices: &Value| !devices.to_string().contains(device);
    assert!(gone(&again.eventually("/device", gone).await));
}
