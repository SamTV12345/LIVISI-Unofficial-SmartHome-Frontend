//! One run of the Matter node: the stack, the root and aggregator endpoints, and one endpoint per
//! device. This follows the `bridge` example of `rs-matter`.

use core::pin::pin;
use std::sync::Arc;

use rs_matter::Matter;
use rs_matter::crypto::{Crypto, default_crypto};
use rs_matter::dm::clusters::app::on_off::{self, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET};
use rs_matter::dm::devices::{
    DEV_TYPE_AGGREGATOR, DEV_TYPE_BRIDGED_NODE, DEV_TYPE_ON_OFF_PLUG_IN_UNIT,
};
use rs_matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::dm::networks::eth::EthNetwork;
use rs_matter::dm::{Async, Cluster, DataModel, Dataver, EmptyHandler, Endpoint, Node};
use rs_matter::error::Error;
use rs_matter::pairing::{BasicCommData, DevCommData};
use rs_matter::persist::{KvBlobStore, VENDOR_KEYS_START};
use rs_matter::stack::MatterStack;
use rs_matter::stack::eth::PreexistingEthernet;
use rs_matter::stack::net::std::StdNetStack;
use rs_matter::transport::network::mdns::builtin::BuiltinMdns;
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::{clusters, devices, root_endpoint};

use crate::bridge::{Slot, Switches};
use crate::device::{BridgedHandler, Shared, SwitchHooks};
use crate::pairing::Pairing;

const BUMP_SIZE: usize = 32 * 1024;
/// The endpoint that lists the bridged devices.
const AGGREGATOR_ENDPOINT: u16 = 1;

const SWITCH_CLUSTERS: &[Cluster<'static>] = clusters!(
    desc::DescHandler::CLUSTER,
    BridgedHandler::CLUSTER,
    SwitchHooks::CLUSTER
);

const ROOT: Endpoint<'static> = root_endpoint!(eth);
const AGGREGATOR: Endpoint<'static> = Endpoint::new(
    AGGREGATOR_ENDPOINT,
    devices!(DEV_TYPE_AGGREGATOR),
    clusters!(desc::DescHandler::CLUSTER),
);

/// What the node needs to know about one device.
pub struct Bridged {
    pub endpoint: u16,
    pub unique_id: String,
    pub name: String,
    pub shared: Arc<Shared>,
    pub hooks: SwitchHooks,
}

/// Runs the node until it fails or the caller drops the returned future.
///
/// The stack is leaked: `rs-matter` wants it to live for the whole program and offers no way to
/// take it apart. A restart (the selection changed) costs a few hundred kilobytes; it is rare.
pub async fn run(
    pairing: Pairing,
    port: u16,
    devices: &[Bridged],
    mut store: impl KvBlobStore + rs_matter::utils::sync::MaybeSend,
) -> Result<(), Error> {
    let comm = DevCommData::Passcode(BasicCommData {
        password: rs_matter::pairing::Spake2pVerifierPassword::new_from_ref(
            rs_matter::pairing::Spake2pVerifierPasswordRef::new(&pairing.passcode.to_le_bytes()),
        ),
        discriminator: pairing.discriminator,
    });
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

    let handlers: Vec<_> = devices
        .iter()
        .map(|device| {
            OnOffHandler::new_standalone(
                Dataver::new_rand(&mut rand),
                device.endpoint,
                VENDOR_KEYS_START + 0x10 + device.endpoint,
                &device.hooks,
            )
        })
        .collect();
    let switches = Switches {
        slots: devices
            .iter()
            .zip(&handlers)
            .map(|(device, handler)| Slot {
                endpoint: device.endpoint,
                desc: desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt(),
                on_off: on_off::HandlerAdaptor(handler),
                bridged: BridgedHandler::new(
                    Dataver::new_rand(&mut rand),
                    device.unique_id.clone(),
                    device.name.clone(),
                    device.shared.clone(),
                )
                .adapt(),
            })
            .collect(),
    };

    let mut endpoints = vec![ROOT, AGGREGATOR];
    endpoints.extend(devices.iter().map(|device| {
        Endpoint::new(
            device.endpoint,
            devices!(DEV_TYPE_ON_OFF_PLUG_IN_UNIT, DEV_TYPE_BRIDGED_NODE),
            SWITCH_CLUSTERS,
        )
    }));
    let node = Node::new(&endpoints);

    let matter = pin!(stack.run_eth(
        PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), BuiltinMdns::new()),
        &crypto,
        data_model(stack.matter(), rand, node, &switches),
        kv,
        (),
    ));
    matter.await
}

fn data_model<'a>(
    matter: &'a Matter<'a>,
    mut rand: impl rand::Rng + Copy,
    node: Node<'a>,
    switches: &'a Switches<'a>,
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
                Async(switches),
            ),
    )
}
