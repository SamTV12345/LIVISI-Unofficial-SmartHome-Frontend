//! The one place where the contexts are wired together: who gets which
//! database, which handlers listen to which events, and what runs in the
//! background. The contexts themselves know nothing about each other, only
//! about the events they publish and read.

use std::env::var;
use std::fs;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use kv::Config;
use livisi_alerting::AlertingService;
use livisi_events::{EventBus, EventBusConfig, ProcessorHandle};
use livisi_infrastructure::Database;
use livisi_registry::{Data, Registry};
use livisi_shc::{ShcApi, ShcClient};
use livisi_snapshots::{ConfigStore, SnapshotRepository, Snapshots};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::cli::Args;
use crate::web::auth::{AuthRuntime, build_auth_runtime};
use crate::web::health::shutdown_signal;
use crate::web::ws::LiveFeed;
use crate::{ingest, refresh, web};

/// What the web layer needs, handed to every request.
#[derive(Clone)]
pub(crate) struct AppState {
    pub shc: ShcApi,
    pub registry: Registry,
    pub bus: Arc<EventBus>,
    pub alerting: Arc<AlertingService>,
    pub live: LiveFeed,
    pub kv_store: kv::Store,
    pub resource_base_url: String,
    pub auth_runtime: AuthRuntime,
}

/// The registry as the configuration the snapshots context keeps.
pub(crate) struct RegistryConfig(pub(crate) Registry);

impl ConfigStore for RegistryConfig {
    fn export(&self) -> Option<Value> {
        self.0.export()
    }

    fn import(&self, config: Value) -> Result<(), String> {
        self.0.import(config)
    }
}

pub(crate) struct Application {
    router: Router,
    processor: ProcessorHandle,
}

impl Application {
    pub async fn build(args: Args) -> Result<Self, String> {
        let base_url = var("BASE_URL").map_err(|_| "BASE_URL must be set".to_string())?;
        let kv_store = kv::Store::new(Config::new("./db"))
            .map_err(|err| format!("Could not open the local store: {}", err))?;

        // Infrastructure
        let database = Database::from_env().map_err(|err| err.to_string())?;
        database
            .check()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?;
        let bus = EventBus::new(database.clone(), EventBusConfig::default());
        bus.migrate().await.map_err(|err| err.to_string())?;

        // Contexts
        let client = ShcClient::new(base_url.clone());
        let shc = ShcApi::new(&client);
        let registry = Registry::new();
        let alerting = Arc::new(AlertingService::new(database.clone()).await?);
        let snapshots = Snapshots::new(
            SnapshotRepository::new(database).await?,
            Arc::new(RegistryConfig(registry.clone())),
        );

        // Who reacts to what. Every handler is registered before the first
        // event can be published.
        livisi_alerting::subscribe(&bus, alerting.clone());
        livisi_snapshots::subscribe(&bus, snapshots.clone());
        let processor = bus.spawn_processor();

        let live = LiveFeed::new();

        // Initial state of the registry
        if let Some(path) = &args.file {
            load_from_file(&registry, path);
        } else if args.restore {
            log::info!("Restoring configuration from the latest snapshot.");
            if let Err(err) = snapshots.restore_latest().await {
                log::error!("Could not restore snapshot: {}", err);
            }
        } else {
            refresh::refresh_and_announce(&client, &shc, &registry, &bus).await;
        }

        // Realtime events of the SHC
        if args.file.is_none() {
            let (events_tx, events_rx) = mpsc::channel(1024);
            ingest::spawn(events_rx, registry.clone(), bus.clone(), live.clone());
            let classic = registry.clone();
            livisi_shc::listener::spawn(
                client.clone(),
                move || classic.is_classic_controller(),
                events_tx,
            );
        }

        spawn_daily_refresh(
            args.restore,
            client.clone(),
            shc.clone(),
            registry.clone(),
            bus.clone(),
        );

        let state = AppState {
            shc,
            registry,
            bus,
            alerting,
            live,
            kv_store,
            resource_base_url: base_url.replace(":8080", ""),
            auth_runtime: build_auth_runtime().await,
        };

        Ok(Self {
            router: web::router::build(state),
            processor,
        })
    }

    pub async fn run(self) -> std::io::Result<()> {
        log::info!("Starting Axum server at port 8000. The UI is served at /ui/");
        let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await?;
        let served = axum::serve(listener, self.router)
            .with_graceful_shutdown(shutdown_signal())
            .await;
        self.processor.stop(Duration::from_secs(10)).await;
        served
    }
}

fn load_from_file(registry: &Registry, path: &str) {
    log::info!("Reading from file: {}", path);
    match fs::read_to_string(path) {
        Ok(content) => match serde_json::from_str::<Data>(&content) {
            Ok(data) => registry.write(|current| current.clone_from(&data)),
            Err(err) => log::error!("Error: {}", err),
        },
        Err(err) => log::error!("Error: {}", err),
    }
}

/// Refresh the cache slightly more than once a day, matching the previous
/// schedule (1 day + 10 minutes). `interval` fires immediately on its first
/// tick, which we discard so we don't repeat the initial refresh done above.
fn spawn_daily_refresh(
    restore: bool,
    client: ShcClient,
    shc: ShcApi,
    registry: Registry,
    bus: Arc<EventBus>,
) {
    tokio::spawn(async move {
        log::info!("Starting scheduler");
        let period = Duration::from_secs(24 * 60 * 60 + 10 * 60);
        let mut interval = tokio::time::interval(period);
        interval.tick().await;
        loop {
            interval.tick().await;
            if restore {
                log::info!("Skipping refresh in restore mode.");
                continue;
            }
            log::info!("Fetching data");
            refresh::refresh_and_announce(&client, &shc, &registry, &bus).await;
        }
    });
}
