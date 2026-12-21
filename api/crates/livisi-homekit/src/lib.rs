//! Adapter: shows the devices selected for `homekit` to Apple Home over the classic HomeKit
//! Accessory Protocol (HAP) - unlike Matter, HAP needs no separate Home Hub to pair, which is
//! exactly the restriction this adapter exists to route around.
//!
//! The shape mirrors `livisi-matter`'s own `lib.rs` closely on purpose: a `spawn`/`supervise`
//! loop reads the devices currently selected for this protocol, (re)starts the server for them,
//! and restarts it whenever the selection changes. Everything that is not HomeKit lives behind
//! the ports of `livisi-exposure`.

pub mod device;
pub mod mdns;
#[cfg(test)]
mod memory;
pub mod model;
pub mod pairing;
pub mod server;
pub mod srp;
pub mod store;
pub mod tlv;
pub mod transport;

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::{Ability, DeviceId, ExposedDevice, Protocol, StateChange};
use tokio::net::TcpListener;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::device::{Kind, Reported, Shared};
use crate::mdns::{Category, HapAdvertiser, HapServiceRecord};
use crate::pairing::PairingStore;
use crate::server::{AccessoryEntry, Registry};

/// The port a HAP accessory server listens on by default. Distinct from Matter's 5540 and from
/// any real Apple accessory's usual high ephemeral-looking port - any free TCP port works, HAP
/// controllers always discover it through mDNS rather than assuming a well-known port.
pub const DEFAULT_PORT: u16 = 5541;

const RETRY: Duration = Duration::from_secs(5);
const SELECTION_CHECK: Duration = Duration::from_secs(5);
const BRIDGE_NAME: &str = "LIVISI Bridge";

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
}

fn protocol() -> Protocol {
    Protocol::new("homekit").expect("homekit is a valid protocol name")
}

fn kind_of(device: &ExposedDevice) -> Option<Kind> {
    device.abilities.first().map(|ability| match ability {
        Ability::Switch { .. } => Kind::Switch,
        Ability::Light {
            brightness: Some(_),
            ..
        } => Kind::DimmableLight,
        Ability::Light { .. } => Kind::Lamp,
        Ability::Contact { .. } => Kind::Contact,
        Ability::Thermostat { .. } => Kind::Thermostat,
    })
}

/// Whether HAP can carry the device. What it cannot carry is not offered to select.
pub fn supports(device: &ExposedDevice) -> bool {
    kind_of(device).is_some()
}

fn category_of(kind: Kind) -> Category {
    match kind {
        Kind::Switch => Category::Outlet,
        Kind::Lamp | Kind::DimmableLight => Category::Lightbulb,
        Kind::Contact => Category::Sensor,
        Kind::Thermostat => Category::Thermostat,
    }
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
            // For a contact the state HAP reports is "open".
            Ability::Contact { open } => reported.on = Some(*open),
            Ability::Thermostat { current, target } => {
                reported.temperature = *current;
                reported.target = *target;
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

/// What a person needs to pair a controller with this bridge, once it has made its identity -
/// made the first time any device is offered to HomeKit. No QR code: HAP's QR payload is a
/// tightly bit-packed format of its own, and the manual 8-digit code alone is sufficient for
/// Apple Home's "Enter Code Manually" pairing flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingInfo {
    /// The code to type in, formatted as HAP shows it: `XXX-XX-XXX`.
    pub manual_code: String,
}

/// The bridge's current pairing code, or `None` before it has made an identity (nothing has ever
/// been selected for HomeKit yet). Never makes one on its own - that only happens once the
/// server actually has a device to serve.
pub async fn pairing_info(store: &dyn ProtocolStore) -> Result<Option<PairingInfo>, String> {
    Ok(store::setup_code(store, &protocol())
        .await?
        .map(|manual_code| PairingInfo { manual_code }))
}

/// Starts the adapter on the given runtime; returns a handle that keeps running (and restarting
/// itself) until the process ends or the handle is aborted.
pub fn spawn(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    config: Config,
    runtime: Handle,
) -> tokio::task::JoinHandle<()> {
    runtime.spawn(supervise(service, store, config))
}

async fn supervise(service: Arc<ExposureService>, store: Arc<dyn ProtocolStore>, config: Config) {
    loop {
        match selected_devices(&service).await {
            // Nothing selected: nothing is opened, nothing is announced.
            Ok(devices) if devices.is_empty() => {}
            Ok(devices) => {
                if let Err(error) = serve(&service, &store, &config, devices).await {
                    log::error!("The HomeKit server stopped: {error}");
                }
            }
            Err(error) => log::warn!("HomeKit cannot read the selection: {error}"),
        }
        tokio::time::sleep(RETRY).await;
    }
}

/// A locally-administered-MAC-shaped `username` is always valid mDNS `id`/hostname material
/// (hex digits and colons only), so this just removes the colons for the hostname label.
fn host_name_of(identity_username: &[u8]) -> String {
    let device_id = String::from_utf8_lossy(identity_username);
    format!("{}.local.", device_id.replace(':', ""))
}

/// This machine's own address on whatever network route reaches the internet - good enough to
/// advertise a LAN service on. Opens no connection: UDP `connect` only picks a local route.
fn local_ip() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    socket.local_addr().ok().map(|addr| addr.ip())
}

/// One run of the server for the devices selected right now. Returns when the server fails or
/// the selection changes.
async fn serve(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    config: &Config,
    devices: Vec<ExposedDevice>,
) -> Result<(), String> {
    let protocol = protocol();
    let identity = Arc::new(store::load_or_create_identity(store.as_ref(), &protocol).await?);
    let pairing_store: Arc<Mutex<dyn PairingStore>> = Arc::new(Mutex::new(
        store::PersistentPairingStore::load(store.clone(), protocol.clone()).await?,
    ));
    let is_paired = {
        use std::sync::PoisonError;
        pairing_store
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_paired()
    };

    log::info!(
        "HomeKit is on: {} device(s), port {}, setup code {}",
        devices.len(),
        config.port,
        store::format_setup_code(&String::from_utf8_lossy(&identity.setup_code))
    );

    let mut tasks = Vec::new();
    let mut entries = Vec::new();
    let mut shared_by_id = HashMap::new();
    let mut main_category = Category::Bridge;
    for (index, device) in devices.iter().enumerate() {
        let kind = kind_of(device).ok_or("a selected device is not supported")?;
        if devices.len() == 1 {
            // A bridge with exactly one accessory may advertise that accessory's own category,
            // which is what HAP-NodeJS itself does and what gives the best icon in Apple Home.
            main_category = category_of(kind);
        }
        let shared = Arc::new(Shared::default());
        shared.update(reported_of(device), device.reachable);
        let (commands, mut inbox) = mpsc::unbounded_channel();
        let (command_service, id, command_protocol) =
            (service.clone(), device.id.clone(), protocol.clone());
        tasks.push(tokio::spawn(async move {
            while let Some(command) = inbox.recv().await {
                if let Err(error) = command_service
                    .command(&command_protocol, &id, command)
                    .await
                {
                    log::warn!(
                        "Command {command:?} of HomeKit for {} failed: {error:?}",
                        id.0
                    );
                }
            }
        }));
        shared_by_id.insert(device.id.clone(), shared.clone());
        entries.push(AccessoryEntry {
            // aid 1 is the bridge's own accessory (see `device::build_bridge_accessory`).
            aid: (index as u64) + 2,
            id: device.id.clone(),
            // The room, so devices of the same name in different rooms (a "Raumklima" in
            // every room, say) are not shown as one device: HomeKit has no room grouping of
            // its own for a bridged accessory's name to lean on.
            name: device.friendly_name(),
            kind,
            shared,
            commands,
        });
    }

    let registry = Arc::new(Registry::new(BRIDGE_NAME.to_owned(), entries));
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .map_err(|error| format!("{error}"))?;

    let mut advertiser = match HapAdvertiser::new() {
        Ok(advertiser) => Some(advertiser),
        Err(error) => {
            log::warn!(
                "HomeKit could not start its mDNS advertiser: {error}; it will not be discoverable automatically."
            );
            None
        }
    };
    if let Some(advertiser) = advertiser.as_mut() {
        let device_id = String::from_utf8_lossy(&identity.username).into_owned();
        let record = HapServiceRecord {
            name: BRIDGE_NAME.to_owned(),
            port: config.port,
            config_number: 1,
            device_id: device_id.clone(),
            model: "LIVISI-Bridge-1".to_owned(),
            category: main_category,
            paired: is_paired,
        };
        let addrs: Vec<std::net::IpAddr> = local_ip().into_iter().collect();
        if let Err(error) = advertiser.update(&record, &host_name_of(&identity.username), &addrs) {
            log::warn!("HomeKit could not announce itself over mDNS: {error}");
        }
    }

    tasks.push(tokio::spawn(follow_home(service.clone(), shared_by_id)));
    let (changed_tx, mut changed_rx) = mpsc::channel::<()>(1);
    tasks.push(tokio::spawn(watch_selection(
        service.clone(),
        devices.iter().map(|d| d.id.0.clone()).collect(),
        changed_tx,
    )));

    let accept = tokio::spawn(server::accept_loop(
        listener,
        identity,
        pairing_store,
        registry,
    ));

    // `accept_loop` never returns on its own (an accept error is logged and it keeps looping),
    // so the only thing to wait on here is the selection changing.
    changed_rx.recv().await;
    log::info!("The selection for HomeKit changed; restarting the server.");

    accept.abort();
    if let Some(advertiser) = advertiser.as_mut() {
        let _ = advertiser.stop();
    }
    for task in tasks {
        task.abort();
    }
    Ok(())
}

/// Keeps what HomeKit reports in step with what the home reports.
async fn follow_home(service: Arc<ExposureService>, shared: HashMap<DeviceId, Arc<Shared>>) {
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

fn apply(shared: &HashMap<DeviceId, Arc<Shared>>, device: &ExposedDevice) {
    if let Some(shared) = shared.get(&device.id) {
        shared.update(reported_of(device), device.reachable);
    }
}

/// Tells when the devices selected for HomeKit are no longer the ones the server was built for.
async fn watch_selection(
    service: Arc<ExposureService>,
    current: BTreeSet<String>,
    changed: mpsc::Sender<()>,
) {
    loop {
        tokio::time::sleep(SELECTION_CHECK).await;
        if let Ok(devices) = selected_devices(&service).await {
            let now: BTreeSet<String> = devices.into_iter().map(|d| d.id.0).collect();
            if now != current {
                let _ = changed.send(()).await;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn each_ability_becomes_the_homekit_accessory_kind_that_fits() {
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
            kind(vec![Ability::Thermostat {
                current: Some(20.0),
                target: Some(21.0)
            }]),
            Some(Kind::Thermostat)
        );
    }

    #[test]
    fn what_homekit_reports_follows_the_abilities_with_no_scaling() {
        let reported = |abilities| reported_of(&device(abilities));
        assert_eq!(
            reported(vec![Ability::Switch { on: true }]),
            Reported {
                on: Some(true),
                ..Default::default()
            }
        );
        assert_eq!(
            reported(vec![Ability::Thermostat {
                current: Some(20.25),
                target: Some(21.5)
            }]),
            Reported {
                temperature: Some(20.25),
                target: Some(21.5),
                ..Default::default()
            }
        );
        // For a contact the state reported is "open".
        assert_eq!(
            reported(vec![Ability::Contact { open: true }]),
            Reported {
                on: Some(true),
                ..Default::default()
            }
        );
    }

    #[tokio::test]
    async fn there_is_no_pairing_code_until_an_identity_has_been_made() {
        let store = memory::Memory::default();
        assert_eq!(pairing_info(&store).await, Ok(None));
    }

    #[tokio::test]
    async fn the_pairing_code_shown_is_the_one_of_the_stored_identity_and_stays_the_same() {
        let store = memory::Memory::default();
        let identity = store::load_or_create_identity(&store, &protocol())
            .await
            .unwrap();
        let shown = pairing_info(&store).await.unwrap().unwrap();
        assert_eq!(
            shown.manual_code,
            store::format_setup_code(&String::from_utf8_lossy(&identity.setup_code))
        );
        // A second read gives the very same code back, not a freshly generated one.
        assert_eq!(pairing_info(&store).await.unwrap().unwrap(), shown);
    }

    #[test]
    fn host_names_are_the_device_id_without_colons() {
        assert_eq!(host_name_of(b"11:22:33:44:55:66"), "112233445566.local.");
    }
}
