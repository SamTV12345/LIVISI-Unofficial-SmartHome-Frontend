use super::*;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

fn basic_header(user: &str, password: &str) -> String {
    format!("Basic {}", STANDARD.encode(format!("{user}:{password}")))
}

#[tokio::test]
async fn without_auth_everything_is_open_and_login_is_unavailable() {
    let gateway = Gateway::start().await;
    assert_eq!(gateway.status_of("/status").await, 200);
    let config = assert_ok(gateway.get("/api/server").await);
    assert_eq!(config["authMode"], "none");
    assert_eq!(config["basicAuth"], false);
    assert_eq!(config["oidcConfigured"], false);
    let (status, _) = gateway
        .post("/login", json!({"username": "a", "password": "b"}))
        .await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn basic_auth_protects_the_api_but_not_health_ui_or_login() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;

    let response = gateway
        .http
        .get(gateway.url("/status"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
    assert_eq!(
        response.headers()["www-authenticate"],
        "Basic realm=\"LIVISI\""
    );

    for path in ["/health/live", "/health/ready", "/api/server", "/ui/"] {
        assert_eq!(gateway.status_of(path).await, 200, "{path} must stay open");
    }
    assert_eq!(gateway.status_of("/api-docs/openapi.json").await, 401);

    let (status, _) = gateway
        .send(
            gateway
                .http
                .get(gateway.url("/status"))
                .header("authorization", basic_header("sam", "geheim")),
        )
        .await;
    assert_eq!(status, 200);
}

#[tokio::test]
async fn basic_auth_rejects_wrong_and_malformed_credentials() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;
    for header in [
        basic_header("sam", "falsch"),
        basic_header("jemand", "geheim"),
        basic_header("sam", ""),
        "Basic !!!not-base64".to_string(),
        format!("Basic {}", STANDARD.encode("no-colon")),
        "Bearer abc".to_string(),
        "".to_string(),
    ] {
        let (status, _) = gateway
            .send(
                gateway
                    .http
                    .get(gateway.url("/device"))
                    .header("authorization", header.clone()),
            )
            .await;
        assert_eq!(status, 401, "{header:?}");
    }
}

#[tokio::test]
async fn basic_auth_accepts_the_credentials_in_the_query_for_websockets() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;
    let encoded = urlencoding::encode(&basic_header("sam", "geheim")).into_owned();
    assert_eq!(
        gateway
            .status_of(&format!("/device?authorization={encoded}"))
            .await,
        200
    );
    // `+` stands for a space in a query
    let plus = basic_header("sam", "geheim").replace(' ', "+");
    assert_eq!(
        gateway
            .status_of(&format!("/device?authorization={plus}"))
            .await,
        200
    );
}

#[tokio::test]
async fn the_login_endpoint_checks_the_basic_credentials() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;
    let config = assert_ok(gateway.get("/api/server").await);
    assert_eq!(config["authMode"], "basic");
    assert_eq!(config["basicAuth"], true);

    let (status, body) = gateway
        .post("/login", json!({"username": "sam", "password": "geheim"}))
        .await;
    assert_eq!((status, body), (200, json!("Login successful")));
    let (status, _) = gateway
        .post("/login", json!({"username": "sam", "password": "nope"}))
        .await;
    assert_eq!(status, 401);
}

#[tokio::test]
async fn whoever_tries_many_passwords_is_turned_away_at_the_login_and_at_the_api() {
    let gateway = Gateway::start_with(Options {
        auth: basic("sam", "geheim"),
        ..Options::default()
    })
    .await;
    let get = |header: Option<String>, client: &str| {
        let request = gateway
            .http
            .get(gateway.url("/status"))
            .header("x-forwarded-for", client);
        match header {
            Some(header) => request.header("authorization", header),
            None => request,
        }
    };
    // Without a login at all there is nothing to guess.
    for _ in 0..20 {
        assert_eq!(gateway.send(get(None, "203.0.113.1")).await.0, 401);
    }
    // Half of the guesses at the API, half at the login: they count together.
    for guess in 0..5 {
        let header = basic_header("sam", &format!("api-{guess}"));
        let (status, _) = gateway.send(get(Some(header), "203.0.113.1")).await;
        assert_eq!(status, 401);
    }
    let login = |password: String| {
        gateway
            .http
            .post(gateway.url("/login"))
            .header("x-forwarded-for", "203.0.113.1")
            .json(&json!({"username": "sam", "password": password}))
    };
    for guess in 0..5 {
        let (status, _) = gateway.send(login(format!("login-{guess}"))).await;
        assert_eq!(status, 401);
    }
    let response = login("geheim".to_string()).send().await.unwrap();
    assert_eq!(response.status(), 429);
    let wait: u64 = response.headers()["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    let right = Some(basic_header("sam", "geheim"));
    let (status, _) = gateway.send(get(right.clone(), "203.0.113.1")).await;
    assert_eq!(status, 429);
    let (status, _) = gateway.send(get(right, "203.0.113.2")).await;
    assert_eq!(status, 200, "somebody else can still log in");
}

#[tokio::test]
async fn the_legacy_basic_auth_flag_still_works() {
    let gateway = Gateway::start_with(Options {
        auth: HashMap::from([
            ("BASIC_AUTH".to_string(), "true".to_string()),
            ("BASIC_USERNAME".to_string(), "a".to_string()),
            ("BASIC_PASSWORD".to_string(), "b".to_string()),
        ]),
        ..Options::default()
    })
    .await;
    assert_eq!(gateway.status_of("/status").await, 401);
    let off = Gateway::start_with(Options {
        auth: HashMap::from([("BASIC_AUTH".to_string(), "off".to_string())]),
        ..Options::default()
    })
    .await;
    assert_eq!(off.status_of("/status").await, 200);
}

#[tokio::test]
async fn bad_auth_settings_stop_the_start_with_a_clear_message() {
    login_for_the_mock();
    for (variables, expected) in [
        (
            HashMap::from([("AUTH_MODE".to_string(), "kerberos".to_string())]),
            "Unsupported AUTH_MODE",
        ),
        (
            HashMap::from([("AUTH_MODE".to_string(), "basic".to_string())]),
            "BASIC_USERNAME is required",
        ),
        (
            HashMap::from([("AUTH_MODE".to_string(), "oidc".to_string())]),
            "OIDC_REDIRECT_URI is required",
        ),
    ] {
        let mock = MockShc::start().await;
        let schema = fresh_schema().await;
        let settings = Settings {
            mode: crate::application::Mode::Proxy,
            base_url: mock.base_url(),
            listen: "127.0.0.1:0".to_string(),
            database_url: Some(url_in(&schema)),
            events_port: None,
            matter: BRIDGE_OFF,
            homekit: BRIDGE_OFF,
            radio_port: None,
            sms_url: None,
            weather_url: None,
            prices_url: None,
            auth: AuthSettings::Variables(variables),
        };
        let message = Application::build_with(
            Args {
                file: None,
                restore: true,
            },
            settings,
            None,
        )
        .await
        .err()
        .expect("must not start");
        assert!(message.contains(expected), "{message}");
    }
}

// ---- OIDC against a provider that runs in the test --------------------

mod oidc {
    use super::*;
    use axum::Router;
    use axum::routing::get;
    use jsonwebtoken::{EncodingKey, Header, encode};

    const SECRET: &[u8] = b"an-oidc-test-secret-of-at-least-32-bytes!";

    async fn provider() -> (String, JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let authority = format!("http://{}", listener.local_addr().unwrap());
        let issuer = authority.clone();
        let jwks = json!({"keys": [{
            "kty": "oct",
            "kid": "test-key",
            "alg": "HS256",
            "k": base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(SECRET)
        }]});
        let discovery = json!({"issuer": issuer, "jwks_uri": format!("{authority}/jwks")});
        let app = Router::new()
            .route(
                "/.well-known/openid-configuration",
                get(move || async move { axum::Json(discovery.clone()) }),
            )
            .route(
                "/jwks",
                get(move || async move { axum::Json(jwks.clone()) }),
            );
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (authority, task)
    }

    fn token(authority: &str, claims: Value, key: &[u8], kid: &str) -> String {
        let mut header = Header::new(jsonwebtoken::Algorithm::HS256);
        header.kid = Some(kid.to_string());
        let mut claims = claims;
        claims["iss"] = json!(authority);
        claims["exp"] = claims
            .get("exp")
            .cloned()
            .unwrap_or(json!(4_102_444_800u64));
        encode(&header, &claims, &EncodingKey::from_secret(key).unwrap()).unwrap()
    }

    fn settings(authority: &str, audience: Option<&str>) -> HashMap<String, String> {
        let mut variables = HashMap::from([
            ("AUTH_MODE".to_string(), "oidc".to_string()),
            ("OIDC_AUTHORITY".to_string(), authority.to_string()),
            ("OIDC_CLIENT_ID".to_string(), "livisi-ui".to_string()),
            (
                "OIDC_REDIRECT_URI".to_string(),
                "http://localhost/callback".to_string(),
            ),
        ]);
        if let Some(audience) = audience {
            variables.insert("OIDC_AUDIENCE".to_string(), audience.to_string());
        }
        variables
    }

    async fn bearer(gateway: &Gateway, token: &str) -> u16 {
        gateway
            .send(
                gateway
                    .http
                    .get(gateway.url("/status"))
                    .header("authorization", format!("Bearer {token}")),
            )
            .await
            .0
    }

    #[tokio::test]
    async fn a_valid_token_of_the_provider_is_accepted_and_others_are_not() {
        let (authority, _provider) = provider().await;
        let gateway = Gateway::start_with(Options {
            auth: settings(&authority, None),
            ..Options::default()
        })
        .await;

        let config = assert_ok(gateway.get("/api/server").await);
        assert_eq!(config["authMode"], "oidc");
        assert_eq!(config["oidcConfigured"], true);
        assert_eq!(config["oidcConfig"]["clientId"], "livisi-ui");
        assert_eq!(config["oidcConfig"]["scope"], "openid profile email");

        // Without an audience the token must have been issued to our client.
        let good = token(&authority, json!({"azp": "livisi-ui"}), SECRET, "test-key");
        assert_eq!(bearer(&gateway, &good).await, 200);
        let other_client = token(
            &authority,
            json!({"azp": "someone-else"}),
            SECRET,
            "test-key",
        );
        assert_eq!(bearer(&gateway, &other_client).await, 401);
        let forged = token(
            &authority,
            json!({"azp": "livisi-ui"}),
            b"another-secret-another-secret-123456",
            "test-key",
        );
        assert_eq!(bearer(&gateway, &forged).await, 401);
        let unknown_key = token(&authority, json!({"azp": "livisi-ui"}), SECRET, "other-key");
        assert_eq!(bearer(&gateway, &unknown_key).await, 401);
        let expired = token(
            &authority,
            json!({"azp": "livisi-ui", "exp": 1_000_000u64}),
            SECRET,
            "test-key",
        );
        assert_eq!(bearer(&gateway, &expired).await, 401);
        let wrong_issuer = {
            let mut header = Header::new(jsonwebtoken::Algorithm::HS256);
            header.kid = Some("test-key".to_string());
            encode(
                &header,
                &json!({"iss": "http://evil", "azp": "livisi-ui", "exp": 4_102_444_800u64}),
                &EncodingKey::from_secret(SECRET).unwrap(),
            )
            .unwrap()
        };
        assert_eq!(bearer(&gateway, &wrong_issuer).await, 401);
        assert_eq!(bearer(&gateway, "not-a-jwt").await, 401);

        let response = gateway
            .http
            .get(gateway.url("/status"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 401);
        assert_eq!(
            response.headers()["www-authenticate"],
            "Bearer realm=\"LIVISI\""
        );
        let (status, _) = gateway
            .send(
                gateway
                    .http
                    .get(gateway.url("/status"))
                    .header("authorization", "Basic abc"),
            )
            .await;
        assert_eq!(status, 401);
    }

    #[tokio::test]
    async fn with_an_audience_the_audience_decides() {
        let (authority, _provider) = provider().await;
        let gateway = Gateway::start_with(Options {
            auth: settings(&authority, Some("livisi-api")),
            ..Options::default()
        })
        .await;
        let right = token(&authority, json!({"aud": "livisi-api"}), SECRET, "test-key");
        assert_eq!(bearer(&gateway, &right).await, 200);
        let wrong = token(&authority, json!({"aud": "other-api"}), SECRET, "test-key");
        assert_eq!(bearer(&gateway, &wrong).await, 401);
    }

    #[tokio::test]
    async fn an_unreachable_provider_stops_the_start() {
        login_for_the_mock();
        let mock = MockShc::start().await;
        let schema = fresh_schema().await;
        let settings = Settings {
            mode: crate::application::Mode::Proxy,
            base_url: mock.base_url(),
            listen: "127.0.0.1:0".to_string(),
            database_url: Some(url_in(&schema)),
            events_port: None,
            matter: BRIDGE_OFF,
            homekit: BRIDGE_OFF,
            radio_port: None,
            sms_url: None,
            weather_url: None,
            prices_url: None,
            auth: AuthSettings::Variables(settings("http://127.0.0.1:1", None)),
        };
        let message = Application::build_with(
            Args {
                file: None,
                restore: true,
            },
            settings,
            None,
        )
        .await
        .err()
        .expect("must not start");
        assert!(message.contains("OIDC discovery"), "{message}");
    }
}
