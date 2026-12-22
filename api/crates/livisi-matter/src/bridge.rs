//! The bridged devices as one handler. Matter's own chain of handlers is fixed at compile time;
//! the devices selected for it are only known when the adapter starts, so one handler looks the
//! endpoint up in a list and passes the call on to the cluster handlers of that device.

use core::future::Future;
use core::pin::Pin;

use embassy_futures::select::select_slice;
use rs_matter::dm::clusters::app::level_control::{self, LevelControlHandler};
use rs_matter::dm::clusters::app::on_off::{self, NoLevelControl, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::decl::boolean_state::{self, ClusterHandler as _};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::decl::occupancy_sensing::{self, ClusterHandler as _};
use rs_matter::dm::clusters::decl::smoke_co_alarm::{self, ClusterHandler as _};
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::{
    Handler, HandlerContext, InvokeContext, InvokeReply, LifecycleOp, MatchContext,
    NonBlockingHandler, ReadContext, ReadReply, WriteContext,
};
use rs_matter::error::{Error, ErrorCode};

use rs_matter::dm::clusters::app::thermostat::{self, ThermostatHandler, ThermostatHooks};

use crate::device::{
    BridgedHandler, ContactHandler, LevelHooks, LightHooks, MotionHandler, SmokeHandler,
    SwitchHooks, ThermostatDevice,
};

pub type SwitchHandler<'a> = OnOffHandler<'a, &'a SwitchHooks, NoLevelControl>;
pub type LampHandler<'a> = OnOffHandler<'a, &'a LightHooks, NoLevelControl>;
pub type DimmableOnOff<'a> = OnOffHandler<'a, &'a LightHooks, &'a LevelHooks>;
pub type RoomThermostat<'a> = ThermostatHandler<&'a ThermostatDevice>;
pub type DimmableLevel<'a> = LevelControlHandler<'a, &'a LevelHooks, &'a LightHooks>;

/// The clusters a device has besides the ones every bridged device has.
pub enum Kind<'a> {
    /// A plug or relay.
    Switch(on_off::HandlerAdaptor<&'a SwitchHandler<'a>>),
    /// A light that can only be switched.
    Lamp(on_off::HandlerAdaptor<&'a LampHandler<'a>>),
    /// A light with a brightness.
    Dimmable {
        on_off: on_off::HandlerAdaptor<&'a DimmableOnOff<'a>>,
        level: level_control::HandlerAdaptor<&'a DimmableLevel<'a>>,
    },
    /// A window or door contact.
    Contact(boolean_state::HandlerAdaptor<ContactHandler>),
    Smoke(smoke_co_alarm::HandlerAdaptor<SmokeHandler>),
    Motion(occupancy_sensing::HandlerAdaptor<MotionHandler>),
    /// The heating of a room.
    Thermostat(thermostat::HandlerAdaptor<&'a RoomThermostat<'a>>),
}

pub struct Slot<'a> {
    pub endpoint: u16,
    pub desc: desc::HandlerAdaptor<desc::DescHandler<'static>>,
    pub bridged: rs_matter::dm::clusters::decl::bridged_device_basic_information::HandlerAdaptor<
        BridgedHandler,
    >,
    pub kind: Kind<'a>,
}

pub struct Endpoints<'a> {
    pub slots: Vec<Slot<'a>>,
}

impl<'a> Endpoints<'a> {
    fn slot(&self, endpoint: u16) -> Option<&Slot<'a>> {
        self.slots.iter().find(|slot| slot.endpoint == endpoint)
    }
}

const DESC: u32 = desc::DescHandler::CLUSTER.id;
const BRIDGED: u32 = BridgedHandler::CLUSTER.id;
const ON_OFF: u32 = <SwitchHooks as OnOffHooks>::CLUSTER.id;
const LEVEL: u32 = <LevelHooks as level_control::LevelControlHooks>::CLUSTER.id;
const BOOLEAN_STATE: u32 = ContactHandler::CLUSTER.id;
const SMOKE: u32 = SmokeHandler::CLUSTER.id;
const OCCUPANCY: u32 = MotionHandler::CLUSTER.id;
const THERMOSTAT: u32 = <ThermostatDevice as ThermostatHooks>::CLUSTER.id;

/// Hands a call to the cluster handler `$cluster` of `$slot`; `$otherwise` when the device has none.
macro_rules! route {
    ($slot:expr, $cluster:expr, $otherwise:expr, |$handler:ident| $call:expr) => {
        match ($cluster, &$slot.kind) {
            (DESC, _) => {
                let $handler = &$slot.desc;
                $call
            }
            (BRIDGED, _) => {
                let $handler = &$slot.bridged;
                $call
            }
            (ON_OFF, Kind::Switch($handler)) => $call,
            (ON_OFF, Kind::Lamp($handler)) => $call,
            (
                ON_OFF,
                Kind::Dimmable {
                    on_off: $handler, ..
                },
            ) => $call,
            (
                LEVEL,
                Kind::Dimmable {
                    level: $handler, ..
                },
            ) => $call,
            (BOOLEAN_STATE, Kind::Contact($handler)) => $call,
            (SMOKE, Kind::Smoke($handler)) => $call,
            (OCCUPANCY, Kind::Motion($handler)) => $call,
            (THERMOSTAT, Kind::Thermostat($handler)) => $call,
            _ => $otherwise,
        }
    };
}

impl Handler for Endpoints<'_> {
    fn read(&self, ctx: impl ReadContext, reply: impl ReadReply) -> Result<(), Error> {
        let attr = ctx.attr();
        let (endpoint, cluster) = (attr.endpoint_id, attr.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        route!(
            slot,
            cluster,
            Err(ErrorCode::ClusterNotFound.into()),
            |handler| handler.read(ctx, reply)
        )
    }

    fn write(&self, ctx: impl WriteContext) -> Result<(), Error> {
        let attr = ctx.attr();
        let (endpoint, cluster) = (attr.endpoint_id, attr.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        route!(
            slot,
            cluster,
            Err(ErrorCode::ClusterNotFound.into()),
            |handler| handler.write(ctx)
        )
    }

    fn invoke(&self, ctx: impl InvokeContext, reply: impl InvokeReply) -> Result<(), Error> {
        let cmd = ctx.cmd();
        let (endpoint, cluster) = (cmd.endpoint_id, cmd.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        route!(
            slot,
            cluster,
            Err(ErrorCode::ClusterNotFound.into()),
            |handler| handler.invoke(ctx, reply)
        )
    }

    fn bump_dataver(&self, ctx: impl MatchContext) {
        let (Some(endpoint), Some(cluster)) = (ctx.endpt(), ctx.cluster()) else {
            return;
        };
        let Some(slot) = self.slot(endpoint) else {
            return;
        };
        route!(slot, cluster, (), |handler| handler.bump_dataver(ctx))
    }

    fn lifecycle(&self, ctx: impl HandlerContext, op: LifecycleOp) -> Result<(), Error> {
        // A broadcast: every handler hears it, and the first failure is the one that is reported.
        let mut result = Ok(());
        for slot in &self.slots {
            let outcome = match &slot.kind {
                Kind::Switch(on_off) => on_off.lifecycle(&ctx, op),
                Kind::Lamp(on_off) => on_off.lifecycle(&ctx, op),
                Kind::Dimmable { on_off, level } => {
                    let first = on_off.lifecycle(&ctx, op);
                    first.and(level.lifecycle(&ctx, op))
                }
                Kind::Contact(contact) => contact.lifecycle(&ctx, op),
                Kind::Smoke(smoke) => smoke.lifecycle(&ctx, op),
                Kind::Motion(motion) => motion.lifecycle(&ctx, op),
                Kind::Thermostat(thermostat) => thermostat.lifecycle(&ctx, op),
            };
            result = result.and(outcome);
        }
        result
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        // Every handler has its own background work (persisting, following the home).
        type Work<'w> = Pin<Box<dyn Future<Output = Result<(), Error>> + 'w>>;
        let mut runs: Vec<Work<'_>> = Vec::new();
        for slot in &self.slots {
            match &slot.kind {
                Kind::Switch(on_off) => runs.push(Box::pin(on_off.run(&ctx))),
                Kind::Lamp(on_off) => runs.push(Box::pin(on_off.run(&ctx))),
                Kind::Dimmable { on_off, level } => {
                    runs.push(Box::pin(on_off.run(&ctx)));
                    runs.push(Box::pin(level.run(&ctx)));
                }
                Kind::Contact(contact) => runs.push(Box::pin(contact.run(&ctx))),
                Kind::Smoke(smoke) => runs.push(Box::pin(smoke.run(&ctx))),
                Kind::Motion(motion) => runs.push(Box::pin(motion.run(&ctx))),
                Kind::Thermostat(thermostat) => runs.push(Box::pin(thermostat.run(&ctx))),
            }
        }
        // With no handler this waits forever, as a handler without background work should.
        select_slice(Pin::new(runs.as_mut_slice())).await.0
    }
}

impl NonBlockingHandler for Endpoints<'_> {}
