//! Adapter: shows the devices selected for `matter` to Matter controllers.
//!
//! The gateway is the Matter node (a bridge) and each selected switch is a bridged endpoint.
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

use crate::device::{Shared, SwitchHooks};
use crate::kv::DatabaseKv;
use crate::node::Bridged;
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

/// Starts the adapter on a thread of its own; `runtime` is the gateway's, for the database and the home.
pub fn spawn(
    service: Arc<ExposureService>,
    store: Arc<dyn ProtocolStore>,
    config: Config,
    runtime: Handle,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("matter".to_owned())
        .stack_size(THREAD_STACK)
        .spawn(move || supervise(&service, &store, &config, &runtime))
}

fn protocol() -> Protocol {
    Protocol::new("matter").expect("matter is a valid protocol name")
}

fn is_switch(device: &ExposedDevice) -> bool {
    device
        .abilities
        .iter()
        .any(|ability| matches!(ability, Ability::Switch { .. }))
}

fn switch_state(device: &ExposedDevice) -> Option<bool> {
    device.abilities.iter().find_map(|ability| match ability {
        Ability::Switch { on } => Some(*on),
        _ => None,
    })
}

async fn selected_switches(service: &ExposureService) -> Result<Vec<ExposedDevice>, String> {
    let mut devices = service
        .exposed(&protocol())
        .await
        .map_err(|error| format!("{error:?}"))?;
    devices.retain(is_switch);
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(devices)
}

fn supervise(
    service: &Arc<ExposureService>,
    store: &Arc<dyn ProtocolStore>,
    config: &Config,
    runtime: &Handle,
) {
    loop {
        match runtime.block_on(selected_switches(service)) {
            // Nothing selected: nothing is opened, nothing is announced.
            Ok(devices) if devices.is_empty() => {}
            Ok(devices) => {
                if let Err(error) = serve(service, store, config, runtime, devices) {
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

/// The code a person types into a controller to pair this node, once the node has one: it is made
/// when the first device is offered to Matter. `None` before that.
pub async fn manual_code(store: &dyn ProtocolStore) -> Result<Option<String>, String> {
    let kept = store
        .load(&protocol(), PAIRING_KEY)
        .await
        .map_err(|error| error.0)?;
    Ok(kept
        .as_deref()
        .and_then(Pairing::decode)
        .map(Pairing::manual_code))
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
        let shared = Arc::new(Shared::default());
        shared.update(switch_state(device).unwrap_or(false), device.reachable);
        let (commands, mut inbox) = mpsc::unbounded_channel();
        let (service, id) = (service.clone(), device.id.clone());
        tasks.push(runtime.spawn(async move {
            while let Some(on) = inbox.recv().await {
                if let Err(error) = service
                    .command(&protocol(), &id, Command::SetSwitch(on))
                    .await
                {
                    log::warn!("Switching {} for Matter failed: {error:?}", id.0);
                }
            }
        }));
        shared_by_id.insert(device.id.clone(), shared.clone());
        bridged.push(Bridged {
            endpoint: endpoints::endpoint_of(&assigned, &device.id.0)
                .ok_or("a selected device has no endpoint")?,
            unique_id: format!("livisi-{}", device.id.0),
            name: device.name.clone(),
            hooks: SwitchHooks::new(shared.clone(), commands),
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
    let outcome = futures_lite::future::block_on(futures_lite::future::or(
        async { Some(node::run(pairing, config.port, &bridged, kv).await) },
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
                if let Ok(devices) = selected_switches(&service).await {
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
    if let (Some(shared), Some(on)) = (shared.get(&device.id), switch_state(device)) {
        shared.update(on, device.reachable);
    }
}

/// Tells when the devices selected for Matter are no longer the ones the node was built for.
async fn watch_selection(
    service: Arc<ExposureService>,
    current: BTreeSet<String>,
    changed: oneshot::Sender<()>,
) {
    loop {
        tokio::time::sleep(SELECTION_CHECK).await;
        if let Ok(devices) = selected_switches(&service).await {
            let now: BTreeSet<String> = devices.into_iter().map(|d| d.id.0).collect();
            if now != current {
                let _ = changed.send(());
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;

    #[tokio::test]
    async fn there_is_no_code_until_the_node_has_made_a_pairing() {
        assert_eq!(manual_code(&Memory::default()).await, Ok(None));
    }

    #[tokio::test]
    async fn the_code_shown_is_the_one_of_the_stored_pairing_and_stays_the_same() {
        let store = Memory::default();
        let made = pairing(&store).await.unwrap();
        let shown = manual_code(&store).await.unwrap();
        assert_eq!(shown, Some(made.manual_code()));
        // A second start reads the pairing back instead of making a new one.
        assert_eq!(pairing(&store).await.unwrap(), made);
        assert_eq!(manual_code(&store).await.unwrap(), shown);
    }

    #[tokio::test]
    async fn a_damaged_stored_pairing_gives_no_code() {
        let store = Memory::default();
        store
            .store(&protocol(), PAIRING_KEY, b"not a pairing")
            .await
            .unwrap();
        assert_eq!(manual_code(&store).await, Ok(None));
    }
}
