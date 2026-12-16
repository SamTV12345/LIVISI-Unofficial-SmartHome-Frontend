//! A Matter bridge in front of the LIVISI gateway (spike).
//!
//! It shows one plug socket of the gateway as a Matter "On/Off Plug-in Unit", so Alexa, Google
//! Home or Apple Home can switch it locally. Everything else is left for later.
//!
//! The Matter side follows the `bridge` example of `rs-matter`.
#![recursion_limit = "256"]

mod gateway;
mod mdns;
mod plug;

use core::pin::pin;

use rs_matter::Matter;
use rs_matter::crypto::{Crypto, default_crypto};
use rs_matter::dm::clusters::app::level_control::LevelControlHooks;
use rs_matter::dm::clusters::app::on_off::{self, OnOffHooks};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET};
use rs_matter::dm::devices::{
    DEV_TYPE_AGGREGATOR, DEV_TYPE_BRIDGED_NODE, DEV_TYPE_ON_OFF_PLUG_IN_UNIT,
};
use rs_matter::dm::endpoints::ROOT_ENDPOINT_ID;
use rs_matter::dm::networks::SysNetifs;
use rs_matter::dm::networks::eth::EthNetwork;
use rs_matter::dm::{Async, DataModel, Dataver, EmptyHandler, Endpoint, Node};
use rs_matter::error::Error;
use rs_matter::persist::DirKvBlobStore;
use rs_matter::stack::MatterStack;
use rs_matter::stack::eth::PreexistingEthernet;
use rs_matter::stack::net::std::StdNetStack;
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::{clusters, devices, root_endpoint};
use static_cell::StaticCell;

use crate::plug::{BridgedHandler, GatewayPlug};

const BUMP_SIZE: usize = 32 * 1024;
static MATTER_STACK: StaticCell<MatterStack<BUMP_SIZE, EthNetwork>> = StaticCell::new();

/// Endpoint 1 lists the bridged devices, endpoint 2 is the plug socket.
const PLUG_ENDPOINT: u16 = 2;

const NODE: Node<'static> = Node {
    endpoints: &[
        root_endpoint!(eth),
        Endpoint::new(
            1,
            devices!(DEV_TYPE_AGGREGATOR),
            clusters!(desc::DescHandler::CLUSTER),
        ),
        Endpoint::new(
            PLUG_ENDPOINT,
            devices!(DEV_TYPE_ON_OFF_PLUG_IN_UNIT, DEV_TYPE_BRIDGED_NODE),
            clusters!(
                desc::DescHandler::CLUSTER,
                BridgedHandler::CLUSTER,
                GatewayPlug::CLUSTER
            ),
        ),
    ],
};

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn main() -> Result<(), Error> {
    env_logger::init_from_env(
        env_logger::Env::default().filter_or(env_logger::DEFAULT_FILTER_ENV, "info"),
    );

    let Some(device_id) = setting("MATTER_DEVICE_ID") else {
        eprintln!(
            "MATTER_DEVICE_ID fehlt: die ID des Zwischensteckers aus GET /device des Gateways."
        );
        std::process::exit(2);
    };
    let credentials = setting("LIVISI_USER").zip(setting("LIVISI_PASSWORD"));
    let base = setting("LIVISI_GATEWAY_URL").unwrap_or_else(|| "http://127.0.0.1:8000".to_owned());
    let gateway = gateway::Gateway::new(&base, credentials).expect("the HTTP client can be built");
    let plug = GatewayPlug::start(gateway, device_id);

    let stack = MATTER_STACK.uninit().init_with(MatterStack::init(
        &TEST_DEV_DET,
        TEST_DEV_COMM,
        &TEST_DEV_ATT,
    ));
    let mut store = match setting("MATTER_STATE_DIR") {
        Some(dir) => DirKvBlobStore::new(dir.into()),
        None => DirKvBlobStore::new_default(),
    };
    let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
    let mut rand = crypto.rand()?;

    // Prints the pairing code and the QR text as long as the bridge is not paired yet.
    futures_lite::future::block_on(stack.startup(&crypto, &mut store))?;
    let kv = stack.kv(store);

    let on_off = on_off::OnOffHandler::new_standalone(
        Dataver::new_rand(&mut rand),
        PLUG_ENDPOINT,
        rs_matter::persist::VENDOR_KEYS_START + 0x10,
        &plug,
    );

    let matter = pin!(stack.run_eth(
        PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), mdns::create_mdns()),
        &crypto,
        data_model(stack.matter(), rand, &on_off),
        kv,
        (),
    ));
    futures_lite::future::block_on(matter)
}

fn data_model<'a, H: OnOffHooks, LH: LevelControlHooks>(
    matter: &'a Matter<'a>,
    mut rand: impl rand::Rng + Copy,
    on_off: &'a on_off::OnOffHandler<'a, H, LH>,
) -> impl DataModel + 'a {
    (
        NODE,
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
                |e, c| e == 1 && c == desc::DescHandler::CLUSTER.id,
                Async(desc::DescHandler::new_aggregator(Dataver::new_rand(&mut rand)).adapt()),
            )
            .chain(
                |e, c| e == PLUG_ENDPOINT && c == desc::DescHandler::CLUSTER.id,
                Async(desc::DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
            )
            .chain(
                |e, c| e == PLUG_ENDPOINT && c == GatewayPlug::CLUSTER.id,
                Async(on_off::HandlerAdaptor(on_off)),
            )
            .chain(
                |e, c| e == PLUG_ENDPOINT && c == BridgedHandler::CLUSTER.id,
                Async(BridgedHandler::new(Dataver::new_rand(&mut rand)).adapt()),
            ),
    )
}
