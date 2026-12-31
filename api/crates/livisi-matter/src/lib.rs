//! Adapter: shows the devices selected for `matter` to Matter controllers.
//!
//! The gateway is the Matter node (a bridge) and each selected device is a bridged endpoint:
//! plugs, lights (dimmable or not), window contacts, smoke and motion detectors and the heating
//! of a room.
//! Everything that is not Matter lives behind the ports of `livisi-exposure`. The node listens on
//! a port of its own and announces itself by mDNS only while at least one device is selected.

mod bridge;
mod device;
mod endpoints;
mod kv;
#[cfg(test)]
mod memory;
mod node;
mod pairing;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::{Ability, Command, DeviceId, ExposedDevice, Protocol, StateChange};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};

use crate::device::{
    LevelHooks, LightHooks, Reported, Shared, SwitchHooks, ThermostatDevice, centi_degrees,
};
use crate::kv::DatabaseKv;
use crate::node::{Bridged, Hooks};
use crate::pairing::Pairing;

/// The port Matter nodes listen on by default.
pub const DEFAULT_PORT: u16 = 5540;

const RETRY: Duration = Duration::from_secs(5);
const SELECTION_CHECK: Duration = Duration::from_secs(5);
const PAIRING_KEY: &str = "pairing";
const ENDPOINTS_KEY: &str = "endpoints";
/// `rs-matter` builds its state in place on the stack of the thread that starts it.
const THREAD_STACK: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
}

/// Asks the currently running node, from outside the Matter thread, to open a fresh
/// commissioning window on its existing pairing code.
///
/// This exists for pairing a *second* ecosystem (e.g. Apple Home) onto a bridge an ecosystem
/// like Alexa already commissioned: Alexa's own multi-admin "share" UI is not offered for every
/// device (it appears to depend on the device being recognised as a certified product, which
/// this bridge is not), so there is otherwise no way to make the bridge commissionable again.
#[derive(Clone)]
pub struct MatterControl {
    reopen: mpsc::Sender<node::ReopenReply>,
}

/// How long [`MatterControl::reopen_pairing_window`] waits for a running node to pick the
/// request up and answer it, before giving up.
const REOPEN_WINDOW_TIMEOUT: Duration = Duration::from_secs(10);

impl MatterControl {
    /// Opens a fresh commissioning window, valid for a few minutes, on the gateway's existing
    /// pairing code (the same code or QR text [`pairing_info`] already returns).
    ///
    /// Fails if no node is currently running - nothing is selected for Matter yet, or one is
    /// restarting for the selection having just changed - or if `rs-matter` itself refuses.
    pub async fn reopen_pairing_window(&self) -> Result<(), String> {
        let attempt = async {
            let (reply, response) = oneshot::channel();
            self.reopen
                .send(reply)
                .await
                .map_err(|_| "Matter ist gerade nicht aktiv.".to_owned())?;
            response
                .await
                .map_err(|_| "Der Matter-Knoten wurde währenddessen neu gestartet.".to_owned())?
        };
        tokio::time::timeout(REOPEN_WINDOW_TIMEOUT, attempt)
            .await
            .map_err(|_| "Matter hat nicht rechtzeitig geantwortet.".to_owned())?
    }
}

/// Starts the adapter on a thread of its own; `runtime` is the gateway's, for the database and the home.
pub fn spawn(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    config: Config,
    runtime: Handle,
) -> std::io::Result<(std::thread::JoinHandle<()>, MatterControl)> {
    // Capacity 1: this is a rare, human-triggered action, not a queue to build up.
    let (reopen_tx, reopen_rx) = mpsc::channel(1);
    let handle = std::thread::Builder::new()
        .name("matter".to_owned())
        .stack_size(THREAD_STACK)
        .spawn(move || supervise(&service, &store, &config, &runtime, reopen_rx))?;
    Ok((handle, MatterControl { reopen: reopen_tx }))
}

fn protocol() -> Protocol {
    Protocol::new("matter").expect("matter is a valid protocol name")
}

/// What a device is in Matter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Switch,
    /// A light that can only be switched.
    Lamp,
    /// A light with a brightness.
    DimmableLight,
    Contact,
    /// The heating of a room.
    Thermostat,
    Smoke,
    Motion,
}

fn kind_of(device: &ExposedDevice) -> Option<Kind> {
    device.abilities.first().and_then(|ability| match ability {
        Ability::Switch { .. } => Some(Kind::Switch),
        Ability::Light {
            brightness: Some(_),
            ..
        } => Some(Kind::DimmableLight),
        Ability::Light { .. } => Some(Kind::Lamp),
        Ability::Contact { .. } => Some(Kind::Contact),
        Ability::Thermostat { .. } => Some(Kind::Thermostat),
        Ability::Smoke { .. } => Some(Kind::Smoke),
        Ability::Motion { .. } => Some(Kind::Motion),
        // It comes besides something else, and is left out.
        Ability::Humidity { .. } => None,
    })
}

/// Whether Matter can carry the device. What it cannot carry is not offered to select.
pub fn supports(device: &ExposedDevice) -> bool {
    kind_of(device).is_some()
}

fn reported_of(device: &ExposedDevice) -> Reported {
    let mut reported = Reported::default();
    for ability in &device.abilities {
        match ability {
            Ability::Switch { on } => reported.on = Some(*on),
            Ability::Light { on, brightness } => {
                reported.on = Some(*on);
                reported.percent = *brightness;
            }
            // For a contact the state is "open".
            Ability::Contact { open } => reported.on = Some(*open),
            Ability::Smoke { alarm, battery_low } => {
                reported.on = Some(*alarm);
                reported.battery_low = *battery_low;
            }
            Ability::Motion { detected } => reported.on = Some(*detected),
            Ability::Humidity { .. } => {}
            Ability::Thermostat { current, target } => {
                reported.temperature = current.map(centi_degrees);
                reported.target = target.map(centi_degrees);
            }
        }
    }
    reported
}

async fn selected_devices(service: &ExposureService) -> Result<Vec<ExposedDevice>, String> {
    let mut devices = service
        .exposed(&protocol())
        .await
        .map_err(|error| format!("{error:?}"))?;
    devices.retain(supports);
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(devices)
}

fn supervise(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    config: &Config,
    runtime: &Handle,
    mut reopen: mpsc::Receiver<node::ReopenReply>,
) {
    loop {
        match runtime.block_on(selected_devices(service)) {
            // Nothing selected: nothing is opened, nothing is announced. A reopen request
            // arriving while this is true waits here until devices are selected and a node
            // actually starts; `MatterControl::reopen_pairing_window` times out rather than
            // waiting on it forever.
            Ok(devices) if devices.is_empty() => {}
            Ok(devices) => {
                if let Err(error) = serve(service, store, config, runtime, devices, &mut reopen) {
                    log::error!("The Matter node stopped: {error}");
                }
            }
            Err(error) => log::warn!("Matter cannot read the selection: {error}"),
        }
        std::thread::sleep(RETRY);
    }
}

/// The pairing of this node: made at random the first time, then kept.
async fn pairing(store: &dyn ProtocolStore) -> Result<Pairing, String> {
    let protocol = protocol();
    let kept = store
        .load(&protocol, PAIRING_KEY)
        .await
        .map_err(|error| error.0)?;
    if let Some(pairing) = kept.as_deref().and_then(Pairing::decode) {
        return Ok(pairing);
    }
    let pairing = Pairing::from_random(rand::random(), rand::random());
    store
        .store(&protocol, PAIRING_KEY, &pairing.encode())
        .await
        .map_err(|error| error.0)?;
    Ok(pairing)
}

/// What a person needs to pair a controller with this node, once the node has made it: it is
/// made when the first device is offered to Matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingInfo {
    /// The code to type in, e.g. `3497-011-2332`.
    pub manual_code: String,
    /// The text of the QR code, `MT:...`.
    pub qr_text: String,
    /// The side length of the QR code in modules.
    pub qr_size: u32,
    /// The modules of the QR code, row by row; `true` is dark.
    pub qr_modules: Vec<bool>,
}

/// The pairing of this node, or `None` before it has one.
pub async fn pairing_info(store: &dyn ProtocolStore) -> Result<Option<PairingInfo>, String> {
    let kept = store
        .load(&protocol(), PAIRING_KEY)
        .await
        .map_err(|error| error.0)?;
    let Some(pairing) = kept.as_deref().and_then(Pairing::decode) else {
        return Ok(None);
    };
    let (qr_size, qr_modules) = pairing.qr_modules()?;
    Ok(Some(PairingInfo {
        manual_code: pairing.manual_code(),
        qr_text: pairing.qr_text()?,
        qr_size,
        qr_modules,
    }))
}

async fn endpoints_for(
    store: &dyn ProtocolStore,
    wanted: &[String],
) -> Result<endpoints::Assigned, String> {
    let protocol = protocol();
    let kept = store
        .load(&protocol, ENDPOINTS_KEY)
        .await
        .map_err(|error| error.0)?
        .map(|bytes| endpoints::decode(&bytes))
        .unwrap_or_default();
    let assigned = endpoints::assign(kept.clone(), wanted);
    if assigned != kept {
        store
            .store(&protocol, ENDPOINTS_KEY, &endpoints::encode(&assigned))
            .await
            .map_err(|error| error.0)?;
    }
    Ok(assigned)
}

/// One run of the node for the devices selected right now. Returns when the node fails or the
/// selection changes.
fn serve(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    config: &Config,
    runtime: &Handle,
    devices: Vec<ExposedDevice>,
    reopen: &mut mpsc::Receiver<node::ReopenReply>,
) -> Result<(), String> {
    let ids: Vec<String> = devices.iter().map(|device| device.id.0.clone()).collect();
    let pairing = runtime.block_on(pairing(store.as_ref()))?;
    let assigned = runtime.block_on(endpoints_for(store.as_ref(), &ids))?;
    log::info!(
        "Matter is on: {} device(s), port {}, pairing code {}",
        devices.len(),
        config.port,
        pairing.manual_code()
    );

    let mut tasks = Vec::new();
    let mut bridged = Vec::new();
    let mut shared_by_id = std::collections::HashMap::new();
    for device in &devices {
        let kind = kind_of(device).ok_or("a selected device is not supported")?;
        let shared = Arc::new(Shared::default());
        shared.update(reported_of(device), device.reachable);
        let (commands, mut inbox) = mpsc::unbounded_channel();
        let (service, id) = (service.clone(), device.id.clone());
        tasks.push(runtime.spawn(async move {
            while let Some(command) = inbox.recv().await {
                if let Err(error) = service.command(&protocol(), &id, command).await {
                    log::warn!(
                        "Command {command:?} of Matter for {} failed: {error:?}",
                        id.0
                    );
                }
            }
        }));
        shared_by_id.insert(device.id.clone(), shared.clone());
        let hooks = match kind {
            Kind::Switch => Hooks::Switch(SwitchHooks::new(
                shared.clone(),
                commands,
                Command::SetSwitch,
            )),
            Kind::Lamp => Hooks::Lamp(LightHooks::new(shared.clone(), commands, Command::SetLight)),
            Kind::DimmableLight => Hooks::Dimmable(
                LightHooks::new(shared.clone(), commands.clone(), Command::SetLight),
                LevelHooks::new(shared.clone(), commands),
            ),
            Kind::Contact => Hooks::Contact,
            Kind::Smoke => Hooks::Smoke,
            Kind::Motion => Hooks::Motion,
            Kind::Thermostat => Hooks::Thermostat(ThermostatDevice::new(shared.clone(), commands)),
        };
        bridged.push(Bridged {
            endpoint: endpoints::endpoint_of(&assigned, &device.id.0)
                .ok_or("a selected device has no endpoint")?,
            unique_id: format!("livisi-{}", device.id.0),
            // The room, so devices of the same name in different rooms (a "Raumklima" in
            // every room, say) are not shown as one device: Matter has no room grouping of
            // its own for a bridged node's name to lean on.
            name: device.friendly_name(),
            hooks,
            shared,
        });
    }

    tasks.push(runtime.spawn(follow_home(service.clone(), shared_by_id)));
    let (changed, selection_changed) = oneshot::channel::<()>();
    tasks.push(runtime.spawn(watch_selection(
        service.clone(),
        ids.into_iter().collect(),
        changed,
    )));

    let kv = DatabaseKv::new(store.clone(), protocol(), runtime.clone());
    let _running = service.running(&protocol());
    let outcome = futures_lite::future::block_on(futures_lite::future::or(
        async { Some(node::run(pairing, config.port, &bridged, kv, reopen).await) },
        async {
            let _ = selection_changed.await;
            None
        },
    ));
    for task in tasks {
        task.abort();
    }
    match outcome {
        Some(Err(error)) => Err(format!("{error:?}")),
        Some(Ok(())) => Err("the node ended".to_owned()),
        None => {
            log::info!("The selection for Matter changed; restarting the node.");
            Ok(())
        }
    }
}

/// Keeps what Matter reports in step with what the home reports.
async fn follow_home(
    service: Arc<ExposureService>,
    shared: std::collections::HashMap<DeviceId, Arc<Shared>>,
) {
    let mut feed = service.changes(&protocol());
    while let Some(change) = feed.next().await {
        match change {
            StateChange::Changed(device) => apply(&shared, &device),
            StateChange::Resync => {
                if let Ok(devices) = selected_devices(&service).await {
                    for device in &devices {
                        apply(&shared, device);
                    }
                }
            }
            StateChange::Removed(_) => {}
        }
    }
}

fn apply(shared: &std::collections::HashMap<DeviceId, Arc<Shared>>, device: &ExposedDevice) {
    if let Some(shared) = shared.get(&device.id) {
        shared.update(reported_of(device), device.reachable);
    }
}

/// Tells when the devices selected for Matter are no longer the ones the node was built for.
///
/// A device can drop out of `exposed()` for one poll without really leaving the selection: a
/// capability's state can be briefly missing from the cache (a race on start-up, a stale read
/// of the home) and `expose()` reports no device at all when a property it needs isn't there.
/// Restarting the whole node on every such blip would tear down every other bridged device's
/// session too, so a change is only acted on once it is still there on the very next check.
async fn watch_selection(
    service: Arc<ExposureService>,
    current: BTreeSet<String>,
    changed: oneshot::Sender<()>,
) {
    let mut debounce = SelectionDebounce::new(current);
    loop {
        tokio::time::sleep(SELECTION_CHECK).await;
        if let Ok(devices) = selected_devices(&service).await {
            let now: BTreeSet<String> = devices.into_iter().map(|d| d.id.0).collect();
            if debounce.observe(now) {
                let _ = changed.send(());
                return;
            }
        }
    }
}

/// Confirms a changed selection before reporting it: [`watch_selection`]'s debounce.
struct SelectionDebounce {
    confirmed: BTreeSet<String>,
    pending: Option<BTreeSet<String>>,
}

impl SelectionDebounce {
    fn new(confirmed: BTreeSet<String>) -> Self {
        Self {
            confirmed,
            pending: None,
        }
    }

    /// `true` once `seen` has differed from the confirmed selection on two checks in a row.
    fn observe(&mut self, seen: BTreeSet<String>) -> bool {
        if seen == self.confirmed {
            self.pending = None;
            return false;
        }
        if self.pending.as_ref() == Some(&seen) {
            true
        } else {
            self.pending = Some(seen);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;

    fn ids(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn selection_debounce_ignores_a_selection_that_stays_the_same() {
        let mut debounce = SelectionDebounce::new(ids(&["a", "b"]));
        assert!(!debounce.observe(ids(&["a", "b"])));
        assert!(!debounce.observe(ids(&["a", "b"])));
    }

    #[test]
    fn selection_debounce_ignores_a_change_seen_only_once() {
        let mut debounce = SelectionDebounce::new(ids(&["a", "b"]));
        // "c" drops out for one check (a capability briefly missing, say), then comes back.
        assert!(!debounce.observe(ids(&["a"])));
        assert!(!debounce.observe(ids(&["a", "b"])));
    }

    #[test]
    fn selection_debounce_fires_once_a_change_is_seen_twice_in_a_row() {
        let mut debounce = SelectionDebounce::new(ids(&["a", "b"]));
        assert!(!debounce.observe(ids(&["a"])));
        assert!(debounce.observe(ids(&["a"])));
    }

    #[test]
    fn selection_debounce_does_not_fire_while_flapping_between_two_different_sets() {
        let mut debounce = SelectionDebounce::new(ids(&["a", "b"]));
        assert!(!debounce.observe(ids(&["a"])));
        assert!(!debounce.observe(ids(&["a", "c"])));
        assert!(!debounce.observe(ids(&["a"])));
    }

    fn device(abilities: Vec<Ability>) -> ExposedDevice {
        ExposedDevice {
            id: DeviceId::from("d"),
            name: "Device".to_owned(),
            room: None,
            abilities,
            reachable: true,
        }
    }

    #[test]
    fn each_ability_becomes_the_matter_device_that_fits() {
        let kind = |abilities| kind_of(&device(abilities));
        assert_eq!(kind(vec![Ability::Switch { on: true }]), Some(Kind::Switch));
        assert_eq!(
            kind(vec![Ability::Light {
                on: true,
                brightness: Some(30)
            }]),
            Some(Kind::DimmableLight)
        );
        assert_eq!(
            kind(vec![Ability::Light {
                on: true,
                brightness: None
            }]),
            Some(Kind::Lamp)
        );
        assert_eq!(
            kind(vec![Ability::Contact { open: false }]),
            Some(Kind::Contact)
        );
        assert_eq!(
            kind(vec![Ability::Smoke {
                alarm: false,
                battery_low: false
            }]),
            Some(Kind::Smoke)
        );
        assert_eq!(
            kind(vec![Ability::Motion { detected: false }]),
            Some(Kind::Motion)
        );
    }

    #[test]
    fn a_thermostat_is_the_heating_of_a_room_in_matter() {
        let thermostat = device(vec![Ability::Thermostat {
            current: Some(20.25),
            target: Some(21.5),
        }]);
        assert!(supports(&thermostat));
        assert_eq!(kind_of(&thermostat), Some(Kind::Thermostat));
        // Matter counts in hundredths of a degree.
        let reported = reported_of(&thermostat);
        assert_eq!(
            (reported.temperature, reported.target),
            (Some(2025), Some(2150))
        );
    }

    #[test]
    fn a_thermostat_that_does_not_know_its_temperature_reports_none() {
        let reported = reported_of(&device(vec![Ability::Thermostat {
            current: None,
            target: Some(19.0),
        }]));
        assert_eq!((reported.temperature, reported.target), (None, Some(1900)));
    }

    #[test]
    fn what_matter_reports_follows_the_abilities() {
        let reported = |abilities| reported_of(&device(abilities));
        assert_eq!(
            reported(vec![Ability::Switch { on: true }]),
            Reported {
                on: Some(true),
                ..Default::default()
            }
        );
        assert_eq!(
            reported(vec![Ability::Light {
                on: false,
                brightness: Some(0)
            }]),
            Reported {
                on: Some(false),
                percent: Some(0),
                ..Default::default()
            }
        );
        assert_eq!(
            reported(vec![Ability::Smoke {
                alarm: true,
                battery_low: true
            }]),
            Reported {
                on: Some(true),
                battery_low: true,
                ..Default::default()
            }
        );
        assert_eq!(
            reported(vec![Ability::Motion { detected: true }]),
            Reported {
                on: Some(true),
                ..Default::default()
            }
        );
        // For a contact the state is "open".
        assert_eq!(
            reported(vec![Ability::Contact { open: true }]),
            Reported {
                on: Some(true),
                ..Default::default()
            }
        );
    }

    #[tokio::test]
    async fn there_is_no_code_until_the_node_has_made_a_pairing() {
        assert_eq!(pairing_info(&Memory::default()).await, Ok(None));
    }

    #[tokio::test]
    async fn the_code_shown_is_the_one_of_the_stored_pairing_and_stays_the_same() {
        let store = Memory::default();
        let made = pairing(&store).await.unwrap();
        let shown = pairing_info(&store).await.unwrap().unwrap();
        assert_eq!(shown.manual_code, made.manual_code());
        assert_eq!(shown.qr_text, made.qr_text().unwrap());
        assert_eq!(shown.qr_modules.len() as u32, shown.qr_size * shown.qr_size);
        // A second start reads the pairing back instead of making a new one.
        assert_eq!(pairing(&store).await.unwrap(), made);
        assert_eq!(pairing_info(&store).await.unwrap().unwrap(), shown);
    }

    #[tokio::test]
    async fn a_damaged_stored_pairing_gives_no_code() {
        let store = Memory::default();
        store
            .store(&protocol(), PAIRING_KEY, b"not a pairing")
            .await
            .unwrap();
        assert_eq!(pairing_info(&store).await, Ok(None));
    }

    /// Starts the node for real, with the heating of a room, a lamp and the detectors. `rs-matter` checks the
    /// configuration of each cluster while the node starts and panics on a wrong one, which would
    /// take the Matter thread down; nothing else runs this check.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_node_starts_and_keeps_running() {
        // The node talks IPv6; where the machine has none (some sandboxes) there is nothing to test.
        if std::net::UdpSocket::bind("[::]:0").is_err() {
            eprintln!("skipped: this machine has no IPv6");
            return;
        }
        let store: Arc<dyn ProtocolStore> = Arc::new(Memory::default());
        let pairing = pairing(store.as_ref()).await.unwrap();
        let (commands, _inbox) = mpsc::unbounded_channel();
        let bridged: Vec<Bridged> = [(2, "heating"), (3, "lamp"), (4, "smoke"), (5, "motion")]
            .into_iter()
            .map(|(endpoint, name)| {
                let shared = Arc::new(Shared::default());
                shared.update(
                    Reported {
                        temperature: Some(2050),
                        target: Some(2100),
                        ..Default::default()
                    },
                    true,
                );
                let hooks = match name {
                    "heating" => {
                        Hooks::Thermostat(ThermostatDevice::new(shared.clone(), commands.clone()))
                    }
                    "smoke" => Hooks::Smoke,
                    "motion" => Hooks::Motion,
                    _ => Hooks::Lamp(LightHooks::new(
                        shared.clone(),
                        commands.clone(),
                        Command::SetLight,
                    )),
                };
                Bridged {
                    endpoint,
                    unique_id: format!("livisi-{name}"),
                    name: name.to_owned(),
                    shared,
                    hooks,
                }
            })
            .collect();
        let kv = DatabaseKv::new(store, protocol(), Handle::current());
        let (stop, stopped) = oneshot::channel::<()>();
        let (reopen_tx, mut reopen_rx) = mpsc::channel(1);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            let _ = stop.send(());
        });
        let node = std::thread::Builder::new()
            .stack_size(THREAD_STACK)
            .spawn(move || {
                futures_lite::future::block_on(futures_lite::future::or(
                    async { Some(node::run(pairing, 25540, &bridged, kv, &mut reopen_rx).await) },
                    async {
                        let _ = stopped.await;
                        None
                    },
                ))
            })
            .unwrap();

        // Asking to reopen the commissioning window must not disturb the running node, and must
        // be answered - this is what lets a second ecosystem be paired later on.
        let (reply, response) = oneshot::channel();
        reopen_tx
            .send(reply)
            .await
            .expect("the node is still running, it should accept the request");
        response
            .await
            .expect("the node is still running, it should answer")
            .expect("rs-matter should accept reopening the window");

        // A panic in the node would show up here as an `Err`; a failure as `Some(Err(..))`.
        let outcome = tokio::task::spawn_blocking(move || node.join())
            .await
            .unwrap();
        let outcome = outcome.expect("the node panicked while starting");
        assert!(outcome.is_none(), "the node ended early: {outcome:?}");
    }
}
