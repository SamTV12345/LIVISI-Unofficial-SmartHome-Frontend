//! The composition root: the one place that knows every part. It picks the
//! adapters (the SHC, Postgres, the event bus, HTTP notifications), hands them
//! to the use cases through their ports, and starts what runs in the
//! background. The dependencies point inwards: adapters know the contexts,
//! the contexts know nothing of the adapters.

use std::env::var;
use std::fs;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::connect_info::IntoMakeServiceWithConnectInfo;
use livisi_events::{EventBus, EventBusConfig, ProcessorHandle};
use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::Protocol;
use livisi_history::{EnergyHistory, HistoryService};
use livisi_home::application::{Controller, HomeEvents, HomeService, HomeState};
use livisi_home::domain::Home;
use livisi_infrastructure::Database;
use livisi_notifications::application::NotificationService;
use livisi_notifiers::{HttpNotifier, SevenSms, WebPush};
use livisi_outside::Internet;
use livisi_postgres::{
    PostgresAssetsRepository, PostgresDeviceKeysRepository, PostgresExposureStore,
    PostgresHistoryStore, PostgresNotificationStore, PostgresPluginTextsRepository,
    PostgresPreheatStore, PostgresReceiverKey, PostgresRulesStore, PostgresSettingsRepository,
    PostgresShcStore, PostgresSnapshotRepository, PostgresUnrecognizedEvents,
    PostgresWatchdogStore,
};
use livisi_preheat::PreheatService;
use livisi_restore::RestoreService;
use livisi_rules::RulesService;
use livisi_sentry::application::SentryService;
use livisi_shc::{ShcClient, ShcController};
use livisi_snapshots::{ConfigStore, Snapshots};
use livisi_watchdog::WatchdogService;
use serde_json::Value;
use tokio::sync::mpsc;

use crate::cli::Args;
use crate::event_bus::{
    BusHomeEvents, BusOutbox, subscribe_notifications, subscribe_sentry, subscribe_snapshots,
};
use crate::exposure::{ChangeBus, ShcHomeAccess};
use crate::receiver::Receiver;
use crate::restore::{ControllerDiscovery, ControllerTarget, SnapshotBlueprints, spawn_finds};
use crate::scenario_messages::ScenarioMessages;
use crate::shc_protocol::DeviceProtocol;
use crate::web::auth::{AuthRuntime, Lookup, build_auth_runtime_from, process_env};
use crate::web::device_keys::DeviceKeyStore;
use crate::web::health::shutdown_signal;
use crate::web::plugin_texts::PluginTextStore;
use crate::web::ui::{AssetSource, AssetStore};
use crate::web::ws::LiveFeed;
use crate::{bridge_watch, energy, history, ingest, preheat, rules, watchdog, web};

/// What the web layer needs, handed to every request.
#[derive(Clone)]
pub(crate) struct AppState {
    /// Whether the gateway fronts an SHC or is the controller itself. The web layer needs it where
    /// standalone has to stand in for what an SHC's websocket would otherwise do.
    pub mode: Mode,
    pub home: HomeService,
    pub history: HistoryService,
    pub energy: EnergyHistory,
    pub rules: Arc<RulesService>,
    pub preheat: Arc<PreheatService>,
    pub bus: Arc<EventBus>,
    pub sentry: Arc<SentryService>,
    pub notifications: Arc<NotificationService>,
    pub watchdog: Arc<WatchdogService>,
    pub scenario_messages: ScenarioMessages,
    pub live: LiveFeed,
    pub exposure: Arc<ExposureService>,
    /// Brings devices back onto a new controller from the saved configuration.
    pub restore: Arc<RestoreService>,
    /// Where the protocol adapters keep their state; the pairing code is read from here.
    pub protocol_store: Arc<dyn ProtocolStore>,
    /// Lets the web layer ask the running Matter node to reopen its commissioning window.
    pub matter_control: livisi_matter::MatterControl,
    pub mqtt: livisi_mqtt::MqttControl,
    pub assets: Arc<dyn AssetStore>,
    pub resource_base_url: String,
    pub asset_source: AssetSource,
    pub plugin_texts: Arc<dyn PluginTextStore>,
    /// The device keys the user keeps here so they cannot get lost.
    pub device_keys: Arc<dyn DeviceKeyStore>,
    /// The door for a radio receiver, if it is open.
    pub receiver: Option<Receiver>,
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
/// Which kind of controller the gateway is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Front a real SHC (`BASE_URL`): its devices, states and settings are the source of truth.
    Proxy,
    /// Be the controller itself: the home is the gateway's own radio-paired devices, no SHC.
    Standalone,
}

pub(crate) struct Settings {
    /// Whether the gateway fronts an SHC (`Proxy`) or is the controller itself (`Standalone`).
    pub mode: Mode,
    /// The SHC, e.g. `http://10.0.0.43:8080`. Empty in standalone mode.
    pub base_url: String,
    /// Where the local key-value store lives.
    /// The address the web server listens on.
    pub listen: String,
    /// Postgres; `None` means `DATABASE_URL` or the compose default.
    pub database_url: Option<String>,
    /// The port of the SHC's event socket, when it is not the controller's own.
    pub events_port: Option<u16>,
    pub matter: BridgeSettings,
    pub homekit: BridgeSettings,
    /// The port for a radio receiver; without one there is no way in for it.
    pub radio_port: Option<u16>,
    /// Where SMS are handed in, if not at seven.io itself.
    pub sms_url: Option<String>,
    /// Where the weather and the price of power are asked for, if not at the usual places.
    pub weather_url: Option<String>,
    pub prices_url: Option<String>,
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
        let mode = match var("MODE")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "" | "proxy" => Mode::Proxy,
            "standalone" => Mode::Standalone,
            other => return Err(format!("MODE '{other}' must be 'proxy' or 'standalone'")),
        };
        // In proxy mode the SHC URL is mandatory; standalone has no SHC to talk to.
        let base_url = match (var("BASE_URL"), mode) {
            (Ok(url), _) => url,
            (Err(_), Mode::Standalone) => String::new(),
            (Err(_), Mode::Proxy) => return Err("BASE_URL must be set".to_string()),
        };
        Ok(Self {
            mode,
            base_url,
            listen: var("LISTEN_ADDR").unwrap_or_else(|_| "0.0.0.0:8000".to_string()),
            database_url: None,
            events_port: port_from_env("SHC_EVENTS_PORT")?,
            radio_port: port_from_env("RADIO_PORT")?,
            sms_url: var("SMS_URL").ok(),
            weather_url: var("WEATHER_URL").ok(),
            prices_url: var("PRICES_URL").ok(),
            matter: BridgeSettings::from_env("MATTER", livisi_matter::DEFAULT_PORT)?,
            homekit: BridgeSettings::from_env("HOMEKIT", livisi_homekit::DEFAULT_PORT)?,
            auth: AuthSettings::Environment,
        })
    }
}

fn port_from_env(name: &str) -> Result<Option<u16>, String> {
    var(name)
        .ok()
        .map(|port| {
            port.trim()
                .parse()
                .map_err(|_| format!("{name} '{port}' is not a port"))
        })
        .transpose()
}

/// A bridge to another ecosystem, as the environment describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BridgeSettings {
    /// Whether the bridge is on when the gateway starts for the first time. After that the switch
    /// in the settings counts, which is kept in the database.
    pub enabled_at_first: bool,
    pub port: u16,
}

impl BridgeSettings {
    /// `<PREFIX>_ENABLED` (`true` or `1`) and `<PREFIX>_PORT`.
    fn from_env(prefix: &str, default_port: u16) -> Result<Self, String> {
        let port_name = format!("{prefix}_PORT");
        Ok(Self {
            enabled_at_first: var(format!("{prefix}_ENABLED"))
                .is_ok_and(|value| matches!(value.trim(), "true" | "1")),
            port: match var(&port_name) {
                Ok(port) => port
                    .trim()
                    .parse()
                    .map_err(|_| format!("{port_name} '{port}' is not a port"))?,
                Err(_) => default_port,
            },
        })
    }
}

pub(crate) struct Application {
    router: Router,
    processor: ProcessorHandle,
    listen: String,
}

impl Application {
    pub async fn build(
        args: Args,
        protocol: Option<Arc<dyn DeviceProtocol>>,
    ) -> Result<Self, String> {
        Self::build_with(args, Settings::from_env()?, protocol).await
    }

    pub async fn build_with(
        args: Args,
        settings: Settings,
        protocol: Option<Arc<dyn DeviceProtocol>>,
    ) -> Result<Self, String> {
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

        // Adapters. In proxy mode the home is backed by the SHC; in standalone by the gateway's
        // own store (the devices it paired over radio), with no SHC to talk to.
        let (controller, shc_client): (Arc<dyn Controller>, Option<ShcClient>) = match settings.mode
        {
            Mode::Proxy => {
                let client = match settings.events_port {
                    Some(port) => ShcClient::new(base_url.clone()).with_events_port(port),
                    None => ShcClient::new(base_url.clone()),
                };
                (Arc::new(ShcController::new(client.clone())), Some(client))
            }
            Mode::Standalone => {
                let store: Arc<dyn crate::shc_store::ShcStore> =
                    Arc::new(PostgresShcStore::new(database.clone()).await?);
                (
                    Arc::new(crate::standalone_controller::StandaloneController::new(
                        store,
                        protocol.clone(),
                    )),
                    None,
                )
            }
        };
        let published: Arc<dyn HomeEvents> = Arc::new(BusHomeEvents::new(bus.clone()));

        // Contexts, each behind its ports
        let state = HomeState::new();
        let home = HomeService::new(controller, state.clone());
        let history_store = Arc::new(PostgresHistoryStore::new(database.clone()).await?);
        let history = HistoryService::new(history_store.clone());
        let energy_history = EnergyHistory::new(history_store);
        let sentry = Arc::new(
            SentryService::new(
                Arc::new(PostgresSettingsRepository::new(database.clone()).await?),
                Arc::new(HttpNotifier::new()?),
            )
            .await?,
        );
        let notifications = Arc::new(
            NotificationService::new(
                Arc::new(PostgresNotificationStore::new(database.clone()).await?),
                Arc::new(WebPush::new()?),
                Arc::new(SevenSms::new(settings.sms_url.as_deref())?),
                Arc::new(BusOutbox(bus.clone())),
            )
            .await?,
        );
        let assets = Arc::new(PostgresAssetsRepository::new(database.clone()).await?);
        let plugin_texts = Arc::new(PostgresPluginTextsRepository::new(database.clone()).await?);
        let device_keys = Arc::new(PostgresDeviceKeysRepository::new(database.clone()).await?);
        let unrecognized_events = PostgresUnrecognizedEvents::new(database.clone()).await?;
        let changes = ChangeBus::new();
        let exposure_store = Arc::new(PostgresExposureStore::new(database.clone()).await?);
        let access = Arc::new(ShcHomeAccess::new(home.clone(), &changes));
        let rules = Arc::new(
            RulesService::new(
                Arc::new(rules::AroundTheHome {
                    internet: Internet::new(
                        settings.weather_url.as_deref(),
                        settings.prices_url.as_deref(),
                    )?,
                    home: home.clone(),
                }),
                Arc::new(rules::AtHome {
                    access: access.clone(),
                    home: home.clone(),
                    notifications: notifications.clone(),
                }),
                Arc::new(PostgresRulesStore::new(database.clone()).await?),
            )
            .await?,
        );
        let preheat = Arc::new(
            PreheatService::new(
                Arc::new(preheat::Rooms {
                    home: home.clone(),
                    history: history.clone(),
                    access: access.clone(),
                }),
                Arc::new(PostgresPreheatStore::new(database.clone()).await?),
            )
            .await?,
        );
        let exposure = Arc::new(ExposureService::new(
            access,
            Arc::new(changes.clone()),
            exposure_store.clone(),
        ));
        // Both bridges always run; one that is switched off sees no devices and opens nothing.
        let bridges = [
            ("matter", "Matter", settings.matter),
            ("homekit", "HomeKit", settings.homekit),
        ]
        .map(|(protocol, name, settings)| {
            let protocol = Protocol::new(protocol).expect("a valid protocol name");
            (protocol, name, settings)
        });
        for (protocol, name, settings) in &bridges {
            let enabled = exposure
                .load_enabled(protocol, settings.enabled_at_first)
                .await
                .map_err(|err| format!("Could not read whether {name} is on: {err:?}"))?;
            if !enabled {
                log::info!("{name} is switched off.");
            }
        }
        let (_handle, matter_control) = livisi_matter::spawn(
            exposure.clone(),
            exposure_store.clone(),
            livisi_matter::Config {
                port: settings.matter.port,
            },
            tokio::runtime::Handle::current(),
        )
        .map_err(|err| format!("Could not start Matter: {err}"))?;
        livisi_homekit::spawn(
            exposure.clone(),
            exposure_store.clone(),
            livisi_homekit::Config {
                port: settings.homekit.port,
            },
            tokio::runtime::Handle::current(),
        );
        // MQTT is switched on and set up in the settings only.
        let mqtt_protocol = Protocol::new("mqtt").expect("a valid protocol name");
        exposure
            .load_enabled(&mqtt_protocol, false)
            .await
            .map_err(|err| format!("Could not read whether MQTT is on: {err:?}"))?;
        let mqtt = livisi_mqtt::spawn(exposure.clone(), exposure_store.clone());
        // The UI's live feed. Built here, before the receiver, so standalone mode can hand a paired
        // device straight to the UI as a found device.
        let live = LiveFeed::new();
        let receiver = match settings.radio_port {
            Some(port) => {
                let key = PostgresReceiverKey::new(database.clone()).await?;
                // SHC mode: `protocol` is the controller engine, injected at
                // startup (see `crate::run`). Before it sees any packet, hand it the
                // persistence port so it can load the network key, the device keys
                // and the pairings and keep `on_packet` synchronous. The
                // open-source build passes `None` and only records what it hears.
                if let Some(protocol) = &protocol {
                    let store: Arc<dyn crate::shc_store::ShcStore> =
                        Arc::new(PostgresShcStore::new(database.clone()).await?);
                    protocol.prepare(store).await;
                }
                // Standalone drives the home from what the engine hears; proxy's
                // home is the SHC's, so there the events are only logged.
                let events = match settings.mode {
                    Mode::Standalone => {
                        let (sender, receiver) = mpsc::unbounded_channel();
                        crate::standalone::spawn(receiver, home.clone(), live.clone());
                        Some(sender)
                    }
                    Mode::Proxy => None,
                };
                Some(Receiver::open(port, &key, protocol, events).await?)
            }
            None => None,
        };
        let snapshots = Snapshots::new(
            Arc::new(PostgresSnapshotRepository::new(database.clone()).await?),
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
        subscribe_notifications(&bus, notifications.clone());
        subscribe_snapshots(&bus, snapshots.clone());
        let has_records = settings.mode == Mode::Proxy;
        history::subscribe(&bus, history.clone(), home.clone(), has_records);
        if has_records {
            energy::subscribe(&bus, energy_history.clone(), home.clone());
        }
        let processor = bus.spawn_processor();

        for (protocol, name, _) in bridges {
            bridge_watch::spawn(exposure.clone(), bus.clone(), protocol, name);
        }
        bridge_watch::spawn(exposure.clone(), bus.clone(), mqtt_protocol, "MQTT");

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

        // Realtime events of the SHC. Only in proxy mode: standalone has no SHC socket — a
        // device's state arrives through the radio engine's events instead.
        if args.file.is_none()
            && let Some(client) = &shc_client
        {
            let (events_tx, events_rx) = mpsc::channel(1024);
            ingest::spawn(
                events_rx,
                home.clone(),
                published.clone(),
                notifications.clone(),
                history::Recorder::spawn(history.clone()),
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

        let watchdog = Arc::new(
            WatchdogService::new(
                Arc::new(watchdog::Home(home.clone())),
                Arc::new(watchdog::Messages {
                    notifications: notifications.clone(),
                    bus: bus.clone(),
                }),
                Arc::new(PostgresWatchdogStore::new(database).await?),
            )
            .await?,
        );
        // From a file or a snapshot there is no controller that could be silent.
        if args.file.is_none() && !args.restore {
            watchdog::spawn(watchdog.clone());
        }

        rules::spawn(rules.clone());
        preheat::spawn(preheat.clone());
        spawn_daily_refresh(args.restore, home.clone(), published.clone());

        let home_of_messages = home.clone();
        let state = AppState {
            mode: settings.mode,
            home,
            history,
            energy: energy_history,
            bus,
            rules,
            preheat,
            sentry,
            watchdog,
            scenario_messages: ScenarioMessages::new(home_of_messages, notifications.clone()),
            notifications,
            live,
            exposure,
            restore,
            protocol_store: exposure_store,
            matter_control,
            mqtt,
            assets,
            asset_source: AssetSource::default(),
            resource_base_url: base_url.replace(":8080", ""),
            plugin_texts,
            device_keys,
            receiver,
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
        let served = axum::serve(listener, with_peer(self.router))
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
            let _ = axum::serve(listener, with_peer(router)).await;
        })
    }
}

/// The login has to know who sends a request.
fn with_peer(router: Router) -> IntoMakeServiceWithConnectInfo<Router, SocketAddr> {
    router.into_make_service_with_connect_info()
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
