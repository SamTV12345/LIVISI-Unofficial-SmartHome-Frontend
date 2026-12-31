use super::*;

#[tokio::test]
async fn it_loads_the_controllers_configuration_at_startup() {
    let gateway = Gateway::start().await;

    let devices = assert_ok(gateway.get("/device").await);
    assert_eq!(
        devices.as_object().map(|d| d.len()).unwrap_or(0),
        19,
        "{devices}"
    );

    let locations = assert_ok(gateway.get("/location").await);
    assert_eq!(locations.as_array().unwrap().len(), 7);

    let capabilities = assert_ok(gateway.get("/capability").await);
    assert_eq!(
        capabilities
            .as_array()
            .map(Vec::len)
            .or(capabilities.as_object().map(|o| o.len())),
        Some(39),
        "{capabilities}"
    );

    let storage = assert_ok(gateway.get("/userstorage").await);
    assert!(storage.is_object() || storage.is_array());

    let all = assert_ok(gateway.get("/api/all").await);
    for key in ["devices", "locations", "status", "messages", "email"] {
        assert!(all.get(key).is_some(), "/api/all lacks {key}: {all}");
    }
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn it_logs_in_once_and_uses_that_token_for_the_initial_requests() {
    let gateway = Gateway::start().await;
    let requests = gateway.mock.requests();
    let first = &requests[0];
    assert_eq!(
        (first.method.as_str(), first.path.as_str()),
        ("POST", "/auth/token")
    );
    // The event socket has a login of its own, which may already be among these.
    let of_the_socket = ["/auth/token", "/events"];
    for call in requests
        .iter()
        .skip(1)
        .filter(|r| !of_the_socket.contains(&r.path.as_str()))
    {
        assert_eq!(
            call.bearer(),
            Some("token-1"),
            "{} {}",
            call.method,
            call.path
        );
    }
    gateway.mock.assert_clean();
}

#[tokio::test]
async fn it_reports_ready_once_the_registry_is_filled() {
    let gateway = Gateway::start().await;
    let ready = assert_ok(gateway.get("/health/ready").await);
    assert_eq!(ready["status"], "ready");
    assert_eq!(ready["checks"]["devicesLoaded"], true);
    // Everybody may ask, so it does not tell what is in the home.
    assert!(ready.get("counts").is_none(), "{ready}");
    assert_eq!(ready["checks"]["statusLoaded"], true);
    let live = assert_ok(gateway.get("/health/live").await);
    assert_eq!(live["status"], "ok");
}

#[tokio::test]
async fn it_starts_with_an_empty_registry_when_the_shc_is_unreachable() {
    let mut mock = MockShc::start().await;
    mock.shutdown();
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    let (status, body) = gateway.get("/health/ready").await;
    assert_eq!(status, 503, "{body}");
    assert_eq!(body["status"], "not_ready");
    assert_eq!(gateway.status_of("/health/live").await, 200);
}

#[tokio::test]
async fn it_starts_without_a_login_when_the_shc_refuses_the_password() {
    let mock = MockShc::start().await;
    mock.set_password("something-else");
    let gateway = Gateway::start_with(Options {
        mock: Some(mock),
        ..Options::default()
    })
    .await;
    assert_eq!(gateway.status_of("/health/ready").await, 503);
    // and the SHC-backed routes answer with a gateway error, not a crash
    assert_eq!(gateway.status_of("/status").await, 502);
}

#[tokio::test]
async fn it_reads_a_registry_file_instead_of_the_shc() {
    let exported = {
        let source = Gateway::start().await;
        let all = assert_ok(source.get("/api/all").await);
        let path = std::env::temp_dir().join(format!("registry-{}.json", Uuid::now_v7()));
        std::fs::write(&path, all.to_string()).unwrap();
        path
    };
    let gateway = Gateway::start_with(Options {
        args: Args {
            file: Some(exported.to_string_lossy().into_owned()),
            restore: false,
        },
        ..Options::default()
    })
    .await;
    let devices = assert_ok(gateway.get("/device").await);
    assert_eq!(devices.as_object().unwrap().len(), 19);
    // Reading from a file must not touch the controller at all.
    assert!(
        gateway.mock.requests().is_empty(),
        "{:?}",
        gateway.mock.requests()
    );
    let _ = std::fs::remove_file(exported);
}

#[tokio::test]
async fn a_missing_or_broken_registry_file_leaves_the_registry_empty() {
    for content in [None, Some("{ not json")] {
        let path = std::env::temp_dir().join(format!("registry-{}.json", Uuid::now_v7()));
        if let Some(content) = content {
            std::fs::write(&path, content).unwrap();
        }
        let gateway = Gateway::start_with(Options {
            args: Args {
                file: Some(path.to_string_lossy().into_owned()),
                restore: false,
            },
            ..Options::default()
        })
        .await;
        assert_eq!(gateway.status_of("/health/ready").await, 503);
        let _ = std::fs::remove_file(path);
    }
}

#[tokio::test]
async fn it_refuses_to_start_without_a_database() {
    login_for_the_mock();
    let mock = MockShc::start().await;
    let settings = Settings {
        mode: crate::application::Mode::Proxy,
        base_url: mock.base_url(),
        listen: "127.0.0.1:0".to_string(),
        database_url: Some("postgres://postgres:postgres@127.0.0.1:1/none".to_string()),
        events_port: None,
        matter: BRIDGE_OFF,
        homekit: BRIDGE_OFF,
        radio_port: None,
        sms_url: None,
        weather_url: None,
        prices_url: None,
        auth: AuthSettings::Variables(HashMap::new()),
    };
    let result = Application::build_with(
        Args {
            file: None,
            restore: false,
        },
        settings,
        None,
    )
    .await;
    let message = result.err().expect("no database, no gateway");
    assert!(message.contains("Postgres"), "{message}");
}

#[tokio::test]
async fn settings_come_from_the_environment() {
    // BASE_URL is the only mandatory variable; the rest has defaults.
    unsafe {
        std::env::remove_var("BASE_URL");
    }
    assert!(Settings::from_env().err().unwrap().contains("BASE_URL"));
    unsafe {
        std::env::set_var("BASE_URL", "http://10.0.0.43:8080");
        std::env::remove_var("LISTEN_ADDR");
        std::env::remove_var("SHC_EVENTS_PORT");
        std::env::remove_var("RADIO_PORT");
    }
    let defaults = Settings::from_env().unwrap();
    assert_eq!(defaults.listen, "0.0.0.0:8000");
    assert_eq!(defaults.events_port, None);
    // Nobody gets a door for a radio receiver without asking for it.
    assert_eq!(defaults.radio_port, None);
    unsafe {
        std::env::set_var("SHC_EVENTS_PORT", "1234");
        std::env::set_var("RADIO_PORT", "5542");
        std::env::set_var("LISTEN_ADDR", "127.0.0.1:9999");
    }
    let custom = Settings::from_env().unwrap();
    assert_eq!(custom.events_port, Some(1234));
    assert_eq!(custom.radio_port, Some(5542));
    assert_eq!(custom.listen, "127.0.0.1:9999");
    unsafe {
        std::env::set_var("SHC_EVENTS_PORT", "not-a-port");
    }
    assert!(
        Settings::from_env()
            .err()
            .unwrap()
            .contains("SHC_EVENTS_PORT")
    );
    unsafe {
        std::env::set_var("SHC_EVENTS_PORT", "1234");
        std::env::remove_var("MATTER_ENABLED");
        std::env::set_var("MATTER_PORT", "6000");
    }
    // Matter starts off until it is asked for, whatever else is set.
    let matter = |enabled_at_first, port| BridgeSettings {
        enabled_at_first,
        port,
    };
    assert_eq!(Settings::from_env().unwrap().matter, matter(false, 6000));
    unsafe {
        std::env::set_var("MATTER_ENABLED", "true");
    }
    assert_eq!(Settings::from_env().unwrap().matter, matter(true, 6000));
    unsafe {
        std::env::remove_var("MATTER_PORT");
    }
    assert_eq!(Settings::from_env().unwrap().matter, matter(true, 5540));
    unsafe {
        std::env::set_var("MATTER_PORT", "nope");
    }
    assert!(Settings::from_env().err().unwrap().contains("MATTER_PORT"));
    unsafe {
        for name in [
            "BASE_URL",
            "KV_PATH",
            "LISTEN_ADDR",
            "SHC_EVENTS_PORT",
            "RADIO_PORT",
            "MATTER_ENABLED",
            "MATTER_PORT",
        ] {
            std::env::remove_var(name);
        }
    }
}
