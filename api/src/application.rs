//! The composition root: the one place that knows every part. It picks the
//! adapters (the SHC, Postgres, the event bus, HTTP notifications), hands them
//! to the use cases through their ports, and starts what runs in the
//! background. The dependencies point inwards: adapters know the contexts,
//! the contexts know nothing of the adapters.

use std::env::var;
use std::fs;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use livisi_events::{EventBus, EventBusConfig, ProcessorHandle};
use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::Protocol;
use livisi_home::application::{HomeEvents, HomeService, HomeState};
use livisi_home::domain::Home;
use livisi_infrastructure::Database;
use livisi_notifiers::HttpNotifier;
use livisi_postgres::{
    PostgresAssetsRepository, PostgresDeviceKeysRepository, PostgresExposureStore,
    PostgresPluginTextsRepository, PostgresSettingsRepository, PostgresSnapshotRepository,
    PostgresUnrecognizedEvents,
};
use livisi_restore::RestoreService;
use livisi_sentry::application::SentryService;
use livisi_shc::{ShcClient, ShcController};
use livisi_snapshots::{ConfigStore, Snapshots};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::cli::Args;
use crate::event_bus::{BusHomeEvents, subscribe_sentry, subscribe_snapshots};
use crate::exposure::{ChangeBus, ShcHomeAccess};
use crate::restore::{ControllerDiscovery, ControllerTarget, SnapshotBlueprints, spawn_finds};
use crate::web::auth::{AuthRuntime, Lookup, build_auth_runtime_from, process_env};
use crate::web::device_keys::DeviceKeyStore;
use crate::web::health::shutdown_signal;
use crate::web::plugin_texts::PluginTextStore;
use crate::web::ui::AssetStore;
use crate::web::ws::LiveFeed;
use crate::{bridge_watch, ingest, web};

/// What the web layer needs, handed to every request.
#[derive(Clone)]
pub(crate) struct AppState {
    pub home: HomeService,
    pub bus: Arc<EventBus>,
    pub sentry: Arc<SentryService>,
    pub live: LiveFeed,
    pub exposure: Arc<ExposureService>,
    /// Brings devices back onto a new controller from the saved configuration.
    pub restore: Arc<RestoreService>,
    /// Where the protocol adapters keep their state; the pairing code is read from here.
    pub protocol_store: Arc<dyn ProtocolStore>,
    /// Whether Matter was switched on for this run.
    pub matter_active: bool,
    /// Lets the web layer ask the running Matter node to reopen its commissioning window.
    /// `None` when Matter is off.
    pub matter_control: Option<livisi_matter::MatterControl>,
    /// Whether HomeKit was switched on for this run.
    pub homekit_active: bool,
    pub assets: Arc<dyn AssetStore>,
    pub resource_base_url: String,
    pub plugin_texts: Arc<dyn PluginTextStore>,
    /// The device keys the user keeps here so they cannot get lost.
    pub device_keys: Arc<dyn DeviceKeyStore>,
    pub unrecognized_events: PostgresUnrecognizedEvents,
    pub auth_runtime: AuthRuntime,
}

/// The home as the configuration the snapshots keep.
pub(crate) struct HomeConfig(pub(crate) HomeState);

impl ConfigStore for HomeConfig {
    fn export(&self) -> Option<Value> {
        self.0.export()
    }

    fn import(&self, config: Value) -> Result<(), String> {
        self.0.import(config)
    }
}

/// Everything the gateway reads from its environment. Tests build it by hand,
/// so they do not share (and race on) the process environment.
pub(crate) struct Settings {
    /// The SHC, e.g. `http://10.0.0.43:8080`.
    pub base_url: String,
    /// Where the local key-value store lives.
    /// The address the web server listens on.
    pub listen: String,
    /// Postgres; `None` means `DATABASE_URL` or the compose default.
    pub database_url: Option<String>,
    /// The port of the SHC's event socket, when it is not the controller's own.
    pub events_port: Option<u16>,
    /// The port of the Matter node; `None` keeps Matter off.
    pub matter_port: Option<u16>,
    /// The port of the HomeKit server; `None` keeps HomeKit off.
    pub homekit_port: Option<u16>,
    pub auth: AuthSettings,
}

pub(crate) enum AuthSettings {
    /// `AUTH_MODE`, `BASIC_*` and `OIDC_*` from the process environment.
    Environment,
    /// The same variables as in the environment, from a map (tests).
    #[cfg_attr(not(test), allow(dead_code))]
    Variables(std::collections::HashMap<String, String>),
}

impl Settings {
    pub fn from_env() -> Result<Self, String> {
        Ok(Self {
            base_url: var("BASE_URL").map_err(|_| "BASE_URL must be set".to_string())?,
            listen: var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:8000".to_string()),
            database_url: None,
            events_port: match var("SHC_EVENTS_PORT") {
                Ok(port) => Some(
                    port.trim()
                        .parse()
                        .map_err(|_| format!("SHC_EVENTS_PORT '{port}' is not a port"))?,
                ),
                Err(_) => None,
            },
            matter_port: matter_port_from_env()?,
            homekit_port: homekit_port_from_env()?,
            auth: AuthSettings::Environment,
        })
    }
}

/// Matter is off unless `MATTER_ENABLED` is `true`; `MATTER_PORT` moves its port.
fn matter_port_from_env() -> Result<Option<u16>, String> {
    let enabled = var("MATTER_ENABLED").is_ok_and(|value| matches!(value.trim(), "true" | "1"));
    if !enabled {
        return Ok(None);
    }
    match var("MATTER_PORT") {
        Ok(port) => port
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("MATTER_PORT '{port}' is not a port")),
        Err(_) => Ok(Some(5540)),
    }
}

/// Starts the Matter bridge when it is switched on (`MATTER_ENABLED`).
fn start_matter(
    port: Option<u16>,
    exposure: &Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
) -> Result<Option<livisi_matter::MatterControl>, String> {
    let Some(port) = port else {
        return Ok(None);
    };
    let (_handle, control) = livisi_matter::spawn(
        exposure.clone(),
        store,
        livisi_matter::Config { port },
        tokio::runtime::Handle::current(),
    )
    .map_err(|err| format!("Could not start Matter: {err}"))?;
    Ok(Some(control))
}

/// HomeKit is off unless `HOMEKIT_ENABLED` is `true`; `HOMEKIT_PORT` moves its port.
fn homekit_port_from_env() -> Result<Option<u16>, String> {
    let enabled = var("HOMEKIT_ENABLED").is_ok_and(|value| matches!(value.trim(), "true" | "1"));
    if !enabled {
        return Ok(None);
    }
    match var("HOMEKIT_PORT") {
        Ok(port) => port
            .trim()
            .parse()
            .map(Some)
            .map_err(|_| format!("HOMEKIT_PORT '{port}' is not a port")),
        Err(_) => Ok(Some(livisi_homekit::DEFAULT_PORT)),
    }
}

/// Starts the HomeKit bridge when it is switched on (`HOMEKIT_ENABLED`).
fn start_homekit(
    port: Option<u16>,
    exposure: &Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
) -> Option<u16> {
    let port = port?;
    livisi_homekit::spawn(
        exposure.clone(),
        store,
        livisi_homekit::Config { port },
        tokio::runtime::Handle::current(),
    );
    Some(port)
}

pub(crate) struct Application {
    router: Router,
    processor: ProcessorHandle,
    listen: String,
}

impl Application {
    pub async fn build(args: Args) -> Result<Self, String> {
        Self::build_with(args, Settings::from_env()?).await
    }

    pub async fn build_with(args: Args, settings: Settings) -> Result<Self, String> {
        let base_url = settings.base_url.clone();

        // Infrastructure
        let database = match &settings.database_url {
            Some(url) => Database::connect(url),
            None => Database::from_env(),
        }
        .map_err(|err| err.to_string())?;
        database
            .check()
            .await
            .map_err(|err| format!("Could not connect to Postgres: {}", err))?;
        let bus = EventBus::new(database.clone(), EventBusConfig::default());
        bus.migrate().await.map_err(|err| err.to_string())?;

        // Adapters
        let client = match settings.events_port {
            Some(port) => ShcClient::new(base_url.clone()).with_events_port(port),
            None => ShcClient::new(base_url.clone()),
        };
        let controller = Arc::new(ShcController::new(client.clone()));
        let published: Arc<dyn HomeEvents> = Arc::new(BusHomeEvents::new(bus.clone()));

        // Contexts, each behind its ports
        let state = HomeState::new();
        let home = HomeService::new(controller, state.clone());
        let sentry = Arc::new(
            SentryService::new(
                Arc::new(PostgresSettingsRepository::new(database.clone()).await?),
                Arc::new(HttpNotifier::new()?),
            )
            .await?,
        );
        let assets = Arc::new(PostgresAssetsRepository::new(database.clone()).await?);
        let plugin_texts = Arc::new(PostgresPluginTextsRepository::new(database.clone()).await?);
        let device_keys = Arc::new(PostgresDeviceKeysRepository::new(database.clone()).await?);
        let unrecognized_events = PostgresUnrecognizedEvents::new(database.clone()).await?;
        let changes = ChangeBus::new();
        let exposure_store = Arc::new(PostgresExposureStore::new(database.clone()).await?);
        let exposure = Arc::new(ExposureService::new(
            Arc::new(ShcHomeAccess::new(home.clone())),
            Arc::new(changes.clone()),
            exposure_store.clone(),
        ));
        let matter_control = start_matter(settings.matter_port, &exposure, exposure_store.clone())?;
        let homekit_active =
            start_homekit(settings.homekit_port, &exposure, exposure_store.clone()).is_some();
        let snapshots = Snapshots::new(
            Arc::new(PostgresSnapshotRepository::new(database).await?),
            Arc::new(HomeConfig(state)),
        );

        // Who reacts to what. Every handler is registered before the first
        // event can be published.
        let restore = Arc::new(RestoreService::new(
            Arc::new(SnapshotBlueprints::new(snapshots.clone())),
            Arc::new(ControllerTarget::new(home.clone())),
            Arc::new(ControllerDiscovery::new(home.clone())),
        ));
        let (finds_tx, finds_rx) = mpsc::unbounded_channel();
        spawn_finds(finds_rx, restore.clone());
        subscribe_sentry(&bus, sentry.clone());
        subscribe_snapshots(&bus, snapshots.clone());
        let processor = bus.spawn_processor();

        for (active, protocol, name) in [
            (settings.matter_port.is_some(), "matter", "Matter"),
            (homekit_active, "homekit", "HomeKit"),
        ] {
            if active {
                let protocol = Protocol::new(protocol).expect("a valid protocol name");
                bridge_watch::spawn(exposure.clone(), bus.clone(), protocol, name);
            }
        }

        let live = LiveFeed::new();

        // Initial state of the home
        if let Some(path) = &args.file {
            load_from_file(&home, path);
        } else if args.restore {
            log::info!("Restoring configuration from the latest snapshot.");
            if let Err(err) = snapshots.restore_latest().await {
                log::error!("Could not restore snapshot: {}", err);
            }
        } else {
            home.refresh(published.as_ref()).await;
        }

        // Realtime events of the SHC
        if args.file.is_none() {
            let (events_tx, events_rx) = mpsc::channel(1024);
            ingest::spawn(
                events_rx,
                home.clone(),
                published.clone(),
                live.clone(),
                changes.clone(),
                finds_tx,
                ingest::spawn_recorder(unrecognized_events.clone()),
            );
            let classic = home.clone();
            livisi_shc::listener::spawn(
                client.clone(),
                move || classic.is_classic_controller(),
                events_tx,
            );
        }

        spawn_daily_refresh(args.restore, home.clone(), published.clone());

        let state = AppState {
            home,
            bus,
            sentry,
            live,
            exposure,
            restore,
            protocol_store: exposure_store,
            matter_active: settings.matter_port.is_some(),
            matter_control,
            homekit_active,
            assets,
            resource_base_url: base_url.replace(":8080", ""),
            plugin_texts,
            device_keys,
            unrecognized_events,
            auth_runtime: match settings.auth {
                AuthSettings::Environment => {
                    let lookup: Lookup = &process_env;
                    build_auth_runtime_from(lookup).await?
                }
                AuthSettings::Variables(variables) => {
                    let lookup = |name: &str| variables.get(name).cloned();
                    build_auth_runtime_from(&lookup).await?
                }
            },
        };

        Ok(Self {
            router: web::router::build(state),
            processor,
            listen: settings.listen,
        })
    }

    pub async fn run(self) -> std::io::Result<()> {
        log::info!(
            "Starting Axum server at {}. The UI is served at /ui/",
            self.listen
        );
        let listener = tokio::net::TcpListener::bind(&self.listen).await?;
        let served = axum::serve(listener, self.router)
            .with_graceful_shutdown(shutdown_signal())
            .await;
        self.processor.stop(Duration::from_secs(10)).await;
        served
    }

    /// Serves on an already bound listener until the returned handle is
    /// aborted; for tests.
    #[cfg(test)]
    pub fn serve_on(self, listener: tokio::net::TcpListener) -> tokio::task::JoinHandle<()> {
        let router = self.router;
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        })
    }
}

fn load_from_file(home: &HomeService, path: &str) {
    log::info!("Reading from file: {}", path);
    match fs::read_to_string(path) {
        Ok(content) => match serde_json::from_str::<Home>(&content) {
            Ok(data) => home.state().write(|current| current.clone_from(&data)),
            Err(err) => log::error!("Error: {}", err),
        },
        Err(err) => log::error!("Error: {}", err),
    }
}

/// Refresh the cache slightly more than once a day, matching the previous
/// schedule (1 day + 10 minutes). `interval` fires immediately on its first
/// tick, which we discard so we don't repeat the initial refresh done above.
fn spawn_daily_refresh(restore: bool, home: HomeService, published: Arc<dyn HomeEvents>) {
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
            home.refresh(published.as_ref()).await;
        }
    });
}
