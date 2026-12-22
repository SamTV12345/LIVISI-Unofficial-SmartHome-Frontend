//! One run of the Matter node: the stack, the root and aggregator endpoints, and one endpoint per
//! device. This follows the `bridge` example of `rs-matter`.

use core::pin::pin;
use std::sync::Arc;

use embassy_futures::select::{Either, select};
use rs_matter::Matter;
use rs_matter::crypto::{Crypto, default_crypto};
use rs_matter::dm::clusters::app::level_control::{self, LevelControlHandler, LevelControlHooks};
use rs_matter::dm::clusters::app::on_off::{self, NoLevelControl, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::app::thermostat::{self, ThermostatHandler, ThermostatHooks};
use rs_matter::dm::clusters::decl::boolean_state::ClusterHandler as _;
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::decl::occupancy_sensing::ClusterHandler as _;
use rs_matter::dm::clusters::decl::smoke_co_alarm::ClusterHandler as _;
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET};
use rs_matter::dm::devices::{
    DEV_TYPE_AGGREGATOR, DEV_TYPE_BRIDGED_NODE, DEV_TYPE_CONTACT_SENSOR, DEV_TYPE_DIMMABLE_LIGHT,
    DEV_TYPE_OCCUPANCY_SENSOR, DEV_TYPE_ON_OFF_LIGHT, DEV_TYPE_ON_OFF_PLUG_IN_UNIT,
    DEV_TYPE_SMOKE_CO_ALARM, DEV_TYPE_THERMOSTAT,
};
use rs_matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::dm::networks::eth::EthNetwork;
use rs_matter::dm::{
    Async, AttrChangeNotifier, AttrId, Cluster, ClusterId, DataModel, Dataver, EmptyHandler,
    Endpoint, EndptId, Node,
};
use rs_matter::error::{Error, ErrorCode};
use rs_matter::pairing::DevCommData;
use rs_matter::persist::{KvBlobStore, VENDOR_KEYS_START};
use rs_matter::stack::MatterStack;
use rs_matter::stack::eth::PreexistingEthernet;
use rs_matter::stack::net::std::StdNetStack;
use rs_matter::transport::network::mdns::builtin::BuiltinMdns;
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::{clusters, devices, root_endpoint};
use tokio::sync::{mpsc, oneshot};

use crate::bridge::{Endpoints, Kind, Slot};
use crate::device::{
    BridgedHandler, ContactHandler, LevelHooks, LightHooks, MotionHandler, Shared, SmokeHandler,
    SwitchHooks, ThermostatDevice,
};
use crate::pairing::Pairing;

/// A reply to a request to reopen the pairing window: `Ok` once the window is open again,
/// an error describing why `rs-matter` refused.
pub type ReopenReply = oneshot::Sender<Result<(), String>>;

/// Does nothing with an attribute-change notification.
///
/// Reopening the commissioning window does not need to tell existing subscribers (e.g. a
/// controller already paired) anything for a *new* controller to be able to join: the window
/// being open is a fact of the protocol, not an attribute a running subscription depends on for
/// this bridge. `rs-matter` itself uses the same kind of no-op notifier for the very first
/// window, opened before anything is paired at all (see `MatterStack::startup`).
struct NoAttrChangeNotify;

impl AttrChangeNotifier for NoAttrChangeNotify {
    fn notify_attr_changed(&self, _endpoint_id: EndptId, _cluster_id: ClusterId, _attr_id: AttrId) {
    }

    fn notify_cluster_changed(&self, _endpoint_id: EndptId, _cluster_id: ClusterId) {}

    fn notify_endpoint_changed(&self, _endpoint_id: EndptId) {}

    fn notify_all_changed(&self) {}
}

const BUMP_SIZE: usize = 32 * 1024;
/// The endpoint that lists the bridged devices.
const AGGREGATOR_ENDPOINT: u16 = 1;

const SWITCH_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    SwitchHooks::CLUSTER
);
const LAMP_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    LightHooks::CLUSTER
);
const DIMMABLE_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    LightHooks::CLUSTER,
    LevelHooks::CLUSTER
);
const CONTACT_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    ContactHandler::CLUSTER
);
const SMOKE_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    SmokeHandler::CLUSTER
);
const MOTION_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    MotionHandler::CLUSTER
);
const THERMOSTAT_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    ThermostatDevice::CLUSTER
);

const ROOT: Endpoint<'static> = root_endpoint!(eth);
const AGGREGATOR: Endpoint<'static> = Endpoint::new(
    AGGREGATOR_ENDPOINT,
    devices!(DEV_TYPE_AGGREGATOR),
    clusters!(desc::DescHandler::CLUSTER),
);

/// What a device does in Matter, with the hooks that carry it out.
pub enum Hooks {
    Switch(SwitchHooks),
    Lamp(LightHooks),
    Dimmable(LightHooks, LevelHooks),
    Contact,
    Smoke,
    Motion,
    Thermostat(ThermostatDevice),
}

/// What the node needs to know about one device.
pub struct Bridged {
    pub endpoint: u16,
    pub unique_id: String,
    pub name: String,
    pub shared: Arc<Shared>,
    pub hooks: Hooks,
}

impl Bridged {
    fn endpoint_definition(&self) -> Endpoint<'static> {
        let (types, clusters) = match self.hooks {
            Hooks::Switch(_) => (
                devices!(DEV_TYPE_ON_OFF_PLUG_IN_UNIT, DEV_TYPE_BRIDGED_NODE),
                SWITCH_CLUSTERS,
            ),
            Hooks::Lamp(_) => (
                devices!(DEV_TYPE_ON_OFF_LIGHT, DEV_TYPE_BRIDGED_NODE),
                LAMP_CLUSTERS,
            ),
            Hooks::Dimmable(..) => (
                devices!(DEV_TYPE_DIMMABLE_LIGHT, DEV_TYPE_BRIDGED_NODE),
                DIMMABLE_CLUSTERS,
            ),
            Hooks::Contact => (
                devices!(DEV_TYPE_CONTACT_SENSOR, DEV_TYPE_BRIDGED_NODE),
                CONTACT_CLUSTERS,
            ),
            Hooks::Smoke => (
                devices!(DEV_TYPE_SMOKE_CO_ALARM, DEV_TYPE_BRIDGED_NODE),
                SMOKE_CLUSTERS,
            ),
            Hooks::Motion => (
                devices!(DEV_TYPE_OCCUPANCY_SENSOR, DEV_TYPE_BRIDGED_NODE),
                MOTION_CLUSTERS,
            ),
            Hooks::Thermostat(_) => (
                devices!(DEV_TYPE_THERMOSTAT, DEV_TYPE_BRIDGED_NODE),
                THERMOSTAT_CLUSTERS,
            ),
        };
        Endpoint::new(self.endpoint, types, clusters)
    }
}

/// The endpoints of the node, in ascending order. `rs-matter` walks through them by number and
/// relies on that: out of order it starts again and again, and a controller that subscribes is
/// sent reports without end. Devices are ordered by their id, not by the endpoint they were once
/// given.
fn endpoint_definitions(devices: &[Bridged]) -> Vec<Endpoint<'static>> {
    let mut endpoints = vec![ROOT, AGGREGATOR];
    endpoints.extend(devices.iter().map(Bridged::endpoint_definition));
    endpoints.sort_by_key(|endpoint| endpoint.id);
    endpoints
}

/// Where in Postgres the handlers of an endpoint keep their attributes. Distinct per handler kind.
fn on_off_key(endpoint: u16) -> u16 {
    VENDOR_KEYS_START + 0x10 + endpoint
}

fn level_key(endpoint: u16) -> u16 {
    VENDOR_KEYS_START + 0x4000 + endpoint
}

fn thermostat_key(endpoint: u16) -> u16 {
    VENDOR_KEYS_START + 0x8000 + endpoint
}

/// Runs the node until it fails or the caller drops the returned future.
///
/// The stack is leaked: `rs-matter` wants it to live for the whole program and offers no way to
/// take it apart. A restart (the selection changed) costs a few hundred kilobytes; it is rare.
///
/// `reopen` carries requests, from outside this node, to open a fresh commissioning window on
/// the gateway's existing pairing code - e.g. so a second ecosystem can be paired once an
/// already-commissioned one (Alexa) does not offer to share the device itself. Each request is
/// serviced as it arrives, without interrupting the node.
pub async fn run(
    pairing: Pairing,
    port: u16,
    devices: &[Bridged],
    mut store: impl KvBlobStore + rs_matter::utils::sync::MaybeSend,
    reopen: &mut mpsc::Receiver<ReopenReply>,
) -> Result<(), Error> {
    let comm = DevCommData::Passcode(pairing.comm_data());
    let slot: &'static mut _ = Box::leak(Box::new(core::mem::MaybeUninit::<
        MatterStack<BUMP_SIZE, EthNetwork>,
    >::uninit()));
    let stack: &'static MatterStack<BUMP_SIZE, EthNetwork> = slot.init_with(
        MatterStack::init_with_port(&TEST_DEV_DET, comm, &TEST_DEV_ATT, port),
    );

    let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
    let mut rand = crypto.rand()?;

    // Opens the pairing window and logs the pairing code and the QR text while nothing is paired.
    stack.startup(&crypto, &mut store).await?;
    let kv = stack.kv(store);

    // The handlers of each kind first, in the order of `devices`, so that the slots can borrow them.
    let mut switches = Vec::new();
    let mut lamps = Vec::new();
    let mut dimmable_on_off = Vec::new();
    let mut dimmable_level = Vec::new();
    let mut thermostats = Vec::new();
    for device in devices {
        let dataver = Dataver::new_rand(&mut rand);
        match &device.hooks {
            Hooks::Switch(hooks) => {
                switches.push(OnOffHandler::<_, NoLevelControl>::new_standalone(
                    dataver,
                    device.endpoint,
                    on_off_key(device.endpoint),
                    hooks,
                ))
            }
            Hooks::Lamp(hooks) => lamps.push(OnOffHandler::<_, NoLevelControl>::new_standalone(
                dataver,
                device.endpoint,
                on_off_key(device.endpoint),
                hooks,
            )),
            Hooks::Dimmable(light, level) => {
                dimmable_on_off.push(OnOffHandler::new(
                    dataver,
                    device.endpoint,
                    on_off_key(device.endpoint),
                    light,
                ));
                dimmable_level.push(LevelControlHandler::new(
                    Dataver::new_rand(&mut rand),
                    device.endpoint,
                    level_key(device.endpoint),
                    level,
                ));
            }
            Hooks::Thermostat(hooks) => thermostats.push(ThermostatHandler::new(
                dataver,
                device.endpoint,
                thermostat_key(device.endpoint),
                hooks,
            )),
            Hooks::Contact | Hooks::Smoke | Hooks::Motion => {}
        }
    }
    // Each light and its brightness have to know of each other.
    for (on_off, level) in dimmable_on_off.iter().zip(&dimmable_level) {
        on_off.init(Some(level));
        level.init(Some(on_off));
    }

    let (mut next_switch, mut next_lamp, mut next_dimmable, mut next_thermostat) = (0, 0, 0, 0);
    let mut slots = Vec::with_capacity(devices.len());
    for device in devices {
        let kind = match device.hooks {
            Hooks::Switch(_) => {
                next_switch += 1;
                Kind::Switch(on_off::HandlerAdaptor(&switches[next_switch - 1]))
            }
            Hooks::Lamp(_) => {
                next_lamp += 1;
                Kind::Lamp(on_off::HandlerAdaptor(&lamps[next_lamp - 1]))
            }
            Hooks::Dimmable(..) => {
                next_dimmable += 1;
                Kind::Dimmable {
                    on_off: on_off::HandlerAdaptor(&dimmable_on_off[next_dimmable - 1]),
                    level: level_control::HandlerAdaptor(&dimmable_level[next_dimmable - 1]),
                }
            }
            Hooks::Thermostat(_) => {
                next_thermostat += 1;
                Kind::Thermostat(thermostat::HandlerAdaptor(
                    &thermostats[next_thermostat - 1],
                ))
            }
            Hooks::Contact => Kind::Contact(
                ContactHandler::new(
                    Dataver::new_rand(&mut rand),
                    device.endpoint,
                    device.shared.clone(),
                )
                .adapt(),
            ),
            Hooks::Smoke => Kind::Smoke(
                SmokeHandler::new(
                    Dataver::new_rand(&mut rand),
                    device.endpoint,
                    device.shared.clone(),
                )
                .adapt(),
            ),
            Hooks::Motion => Kind::Motion(
                MotionHandler::new(
                    Dataver::new_rand(&mut rand),
                    device.endpoint,
                    device.shared.clone(),
                )
                .adapt(),
            ),
        };
        slots.push(Slot {
            endpoint: device.endpoint,
            desc: desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt(),
            bridged: BridgedHandler::new(
                Dataver::new_rand(&mut rand),
                device.unique_id.clone(),
                device.name.clone(),
                device.shared.clone(),
            )
            .adapt(),
            kind,
        });
    }
    let endpoints_handler = Endpoints { slots };

    let endpoints = endpoint_definitions(devices);
    let node = Node::new(&endpoints);

    let mut matter = pin!(stack.run_eth(
        PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), BuiltinMdns::new()),
        &crypto,
        data_model(stack.matter(), rand, node, &endpoints_handler),
        kv,
        (),
    ));

    loop {
        match select(matter.as_mut(), reopen.recv()).await {
            Either::First(result) => return result,
            Either::Second(Some(reply)) => {
                // A fresh crypto instance: it only wraps the fixed device private key and a
                // (fresh) rng, nothing tied to the session the node already has running.
                let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
                let outcome = match stack.open_basic_comm_window(crypto, &NoAttrChangeNotify) {
                    // A window is already open (e.g. still the one `startup` opened, or an
                    // earlier reopen request): that is exactly the state the caller wants, not
                    // a failure.
                    Err(error) if error.code() == ErrorCode::Busy => Ok(()),
                    other => other.map_err(|error| format!("{error:?}")),
                };
                let _ = reply.send(outcome);
            }
            Either::Second(None) => {
                // Nobody can ask again on this channel, but the node itself is unaffected.
            }
        }
    }
}

fn data_model<'a>(
    matter: &'a Matter<'a>,
    mut rand: impl rand::Rng + Copy,
    node: Node<'a>,
    devices: &'a Endpoints<'a>,
) -> impl DataModel + 'a {
    (
        node,
        EmptyHandler
            .chain(
                |e, _| e == ROOT_ENDPOINT_ID,
                Async(MatterStack::<0, EthNetwork>::root_handler(
                    matter,
                    &(),
                    rand,
                )),
            )
            .chain(
                |e, c| e == AGGREGATOR_ENDPOINT && c == desc::DescHandler::CLUSTER.id,
                Async(desc::DescHandler::new_aggregator(Dataver::new_rand(&mut rand)).adapt()),
            )
            .chain(
                |e, _| e >= crate::endpoints::FIRST_DEVICE_ENDPOINT,
                Async(devices),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Out of order, Alexa was sent the first report of its subscription without end (a debug
    /// build of `rs-matter` panics instead).
    #[test]
    fn endpoints_ascend_whatever_order_the_devices_come_in() {
        let devices: Vec<Bridged> = [9, 3, 16, 2]
            .into_iter()
            .map(|endpoint| Bridged {
                endpoint,
                unique_id: format!("livisi-{endpoint}"),
                name: "Fenster".to_owned(),
                shared: Arc::default(),
                hooks: Hooks::Contact,
            })
            .collect();
        let ids: Vec<u16> = endpoint_definitions(&devices)
            .iter()
            .map(|endpoint| endpoint.id)
            .collect();
        assert_eq!(ids, [0, 1, 2, 3, 9, 16]);
    }
}
