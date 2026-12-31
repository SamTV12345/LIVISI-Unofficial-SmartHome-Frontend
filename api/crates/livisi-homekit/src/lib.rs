//! Adapter: shows the devices selected for `homekit` to Apple Home over the classic HomeKit
//! Accessory Protocol (HAP) - unlike Matter, HAP needs no separate Home Hub to pair, which is
//! exactly the restriction this adapter exists to route around.
//!
//! The shape mirrors `livisi-matter`'s own `lib.rs` closely on purpose: a `spawn`/`supervise`
//! loop reads the devices currently selected for this protocol, (re)starts the server for them,
//! and restarts it whenever the selection changes. Everything that is not HomeKit lives behind
//! the ports of `livisi-exposure`.

#[cfg(test)]
mod client_tests;
pub mod device;
pub mod mdns;
#[cfg(test)]
mod memory;
pub mod model;
pub mod numbering;
pub mod pairing;
pub mod server;
pub mod setup;
pub mod srp;
pub mod store;
pub mod tlv;
pub mod transport;

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use livisi_exposure::application::{ExposureService, ProtocolStore};
use livisi_exposure::domain::{Ability, ExposedDevice, Protocol, StateChange};
use tokio::net::TcpListener;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::device::{Kind, Reported, Shared};
use crate::mdns::{Category, HapAdvertiser, HapServiceRecord};
use crate::pairing::PairingStore;
use crate::server::{AccessoryEntry, Registry};
use sha2::{Digest, Sha256};

/// The port a HAP accessory server listens on by default. Distinct from Matter's 5540 and from
/// any real Apple accessory's usual high ephemeral-looking port - any free TCP port works, HAP
/// controllers always discover it through mDNS rather than assuming a well-known port.
pub const DEFAULT_PORT: u16 = 5541;

const RETRY: Duration = Duration::from_secs(5);
const SELECTION_CHECK: Duration = Duration::from_secs(5);
const BRIDGE_NAME: &str = "LIVISI Bridge";
/// Always a bridge, however many devices it offers: the QR code carries the category too, and it
/// must not change with the selection.
const CATEGORY: Category = Category::Bridge;

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
}

fn protocol() -> Protocol {
    Protocol::new("homekit").expect("homekit is a valid protocol name")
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

/// Whether HAP can carry the device. What it cannot carry is not offered to select.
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
            // For a contact the state HAP reports is "open".
            Ability::Contact { open } => reported.on = Some(*open),
            Ability::Smoke { alarm, .. } => reported.on = Some(*alarm),
            Ability::Motion { detected } => reported.on = Some(*detected),
            Ability::Humidity { .. } => {}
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
/// made the first time any device is offered to HomeKit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingInfo {
    /// The code to type in, formatted as HAP shows it: `XXX-XX-XXX`.
    pub manual_code: String,
    /// The text of the QR code, `X-HM://...`.
    pub qr_text: String,
    /// The side length of the QR code in modules.
    pub qr_size: u32,
    /// The modules of the QR code, row by row; `true` is dark.
    pub qr_modules: Vec<bool>,
}

/// The bridge's current pairing code, or `None` before it has made an identity (nothing has ever
/// been selected for HomeKit yet). Never makes one on its own - that only happens once the
/// server actually has a device to serve.
pub async fn pairing_info(store: &dyn ProtocolStore) -> Result<Option<PairingInfo>, String> {
    let Some((device_id, manual_code)) = store::setup_data(store, &protocol()).await? else {
        return Ok(None);
    };
    let qr_text = setup::setup_uri(&manual_code, CATEGORY, &setup::setup_id(&device_id))
        .ok_or("the kept setup code is not one")?;
    let (qr_size, qr_modules) =
        setup::qr_modules(&qr_text).ok_or("the setup code does not fit a QR code")?;
    Ok(Some(PairingInfo {
        manual_code,
        qr_text,
        qr_size,
        qr_modules,
    }))
}

/// Starts the adapter on the given runtime; returns a handle that keeps running (and restarting
/// itself) until the process ends or the handle is aborted.
pub fn spawn(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    config: Config,
    runtime: Handle,
) -> tokio::task::JoinHandle<()> {
    runtime.spawn(supervise(service, store, config, Mdns::default()))
}

/// How the bridge makes itself known on the network.
trait Announcer: Send {
    /// Announces the bridge, or corrects what was announced before.
    fn announce(&mut self, record: &HapServiceRecord);
    fn withdraw(&mut self);
}

/// The real announcement. The daemon is started with the first one and then kept.
#[derive(Default)]
struct Mdns(Option<HapAdvertiser>);

impl Announcer for Mdns {
    fn announce(&mut self, record: &HapServiceRecord) {
        if self.0.is_none() {
            match HapAdvertiser::new() {
                Ok(advertiser) => self.0 = Some(advertiser),
                Err(error) => log::warn!(
                    "HomeKit could not start its mDNS advertiser: {error}; it will not be discoverable automatically."
                ),
            }
        }
        if let Some(advertiser) = self.0.as_mut() {
            let addrs: Vec<std::net::IpAddr> = local_ip().into_iter().collect();
            if let Err(error) = advertiser.update(record, &host_name_of(&record.device_id), &addrs)
            {
                log::warn!("HomeKit could not announce itself over mDNS: {error}");
            }
        }
    }

    fn withdraw(&mut self) {
        if let Some(advertiser) = self.0.as_mut() {
            let _ = advertiser.stop();
        }
    }
}

async fn supervise(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    config: Config,
    mut announcer: impl Announcer,
) {
    loop {
        match selected_devices(&service).await {
            // Nothing selected: nothing is opened, nothing is announced.
            Ok(devices) if devices.is_empty() => {}
            Ok(devices) => {
                if let Err(error) = serve(&service, &store, &config, devices, &mut announcer).await
                {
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
fn host_name_of(device_id: &str) -> String {
    format!("{}.local.", device_id.replace(':', ""))
}

/// This machine's own address on whatever network route reaches the internet - good enough to
/// advertise a LAN service on. Opens no connection: UDP `connect` only picks a local route.
fn local_ip() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    socket.local_addr().ok().map(|addr| addr.ip())
}

/// Changes whenever the accessories do: which there are, their names, services and characteristics.
/// The current values are left out.
fn fingerprint_of(devices: &[(u64, String, Kind)]) -> String {
    let accessories: Vec<_> = devices
        .iter()
        .map(|(aid, name, kind)| device::build_accessory(*aid, name, *kind, &Reported::default()))
        .collect();
    let described = serde_json::to_vec(&accessories).unwrap_or_default();
    Sha256::digest(described)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One run of the server for the devices selected right now. Returns when the server fails or
/// the selection changes.
async fn serve(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    config: &Config,
    devices: Vec<ExposedDevice>,
    announcer: &mut impl Announcer,
) -> Result<(), String> {
    let protocol = protocol();
    let identity = Arc::new(store::load_or_create_identity(store.as_ref(), &protocol).await?);
    let pairing_store =
        store::PersistentPairingStore::load(store.clone(), protocol.clone()).await?;
    let mut paired = pairing_store.paired();
    let pairing_store: Arc<Mutex<dyn PairingStore>> = Arc::new(Mutex::new(pairing_store));
    let aids = store::aids_for(
        store.as_ref(),
        &protocol,
        devices.iter().map(|device| device.id.0.as_str()),
    )
    .await?;

    log::info!(
        "HomeKit is on: {} device(s), port {}, setup code {}",
        devices.len(),
        config.port,
        String::from_utf8_lossy(&identity.setup_code)
    );

    let mut tasks = Vec::new();
    let mut entries = Vec::new();
    let mut described = Vec::new();
    for device in &devices {
        let kind = kind_of(device).ok_or("a selected device is not supported")?;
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
        let aid = numbering::aid_of(&aids, &device.id.0).ok_or("a selected device has no aid")?;
        // The room, so devices of the same name in different rooms (a "Raumklima" in every room,
        // say) are not shown as one device: HomeKit has no room grouping of its own for a bridged
        // accessory's name to lean on.
        let name = device.friendly_name();
        described.push((aid, name.clone(), kind));
        entries.push(AccessoryEntry {
            aid,
            id: device.id.clone(),
            name,
            kind,
            shared,
            commands,
        });
    }

    let registry = Arc::new(Registry::new(BRIDGE_NAME.to_owned(), entries));
    let listener = TcpListener::bind(("0.0.0.0", config.port))
        .await
        .map_err(|error| format!("{error}"))?;

    let config_number =
        store::config_number(store.as_ref(), &protocol, &fingerprint_of(&described)).await?;
    let record = |paired: bool| HapServiceRecord {
        name: BRIDGE_NAME.to_owned(),
        port: config.port,
        config_number,
        device_id: String::from_utf8_lossy(&identity.username).into_owned(),
        model: "LIVISI-Bridge-1".to_owned(),
        category: CATEGORY,
        paired,
    };
    let now_paired = *paired.borrow_and_update();
    announcer.announce(&record(now_paired));

    tasks.push(tokio::spawn(follow_home(service.clone(), registry.clone())));
    let (changed_tx, mut changed_rx) = mpsc::channel::<()>(1);
    tasks.push(tokio::spawn(watch_selection(
        service.clone(),
        devices.iter().map(|d| d.id.0.clone()).collect(),
        changed_tx,
    )));

    let _running = service.running(&protocol);
    let accept = tokio::spawn(server::accept_loop(
        listener,
        identity.clone(),
        pairing_store,
        registry,
    ));

    // `accept_loop` never returns on its own (an accept error is logged and it keeps looping),
    // so what is left to wait for is the selection changing. Until then controllers come and go,
    // and only an unpaired bridge is offered to set up.
    loop {
        tokio::select! {
            _ = changed_rx.recv() => break,
            Ok(()) = paired.changed() => {
                let now_paired = *paired.borrow_and_update();
                announcer.announce(&record(now_paired));
            }
        }
    }
    log::info!("The selection for HomeKit changed; restarting the server.");

    accept.abort();
    announcer.withdraw();
    for task in tasks {
        task.abort();
    }
    Ok(())
}

/// Keeps what HomeKit reports in step with what the home reports.
async fn follow_home(service: Arc<ExposureService>, registry: Arc<Registry>) {
    let mut feed = service.changes(&protocol());
    while let Some(change) = feed.next().await {
        match change {
            StateChange::Changed(device) => apply(&registry, &device),
            StateChange::Resync => {
                if let Ok(devices) = selected_devices(&service).await {
                    for device in &devices {
                        apply(&registry, device);
                    }
                }
            }
            StateChange::Removed(_) => {}
        }
    }
}

fn apply(registry: &Registry, device: &ExposedDevice) {
    registry.update(&device.id, reported_of(device), device.reachable);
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
    use livisi_exposure::domain::DeviceId;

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
        for ability in [
            Ability::Smoke {
                alarm: true,
                battery_low: false,
            },
            Ability::Motion { detected: true },
        ] {
            assert_eq!(reported(vec![ability]).on, Some(true));
        }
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
            String::from_utf8_lossy(&identity.setup_code)
        );
        // A second read gives the very same code back, not a freshly generated one.
        assert_eq!(pairing_info(&store).await.unwrap().unwrap(), shown);
    }

    #[test]
    fn host_names_are_the_device_id_without_colons() {
        assert_eq!(host_name_of("11:22:33:44:55:66"), "112233445566.local.");
    }
}
