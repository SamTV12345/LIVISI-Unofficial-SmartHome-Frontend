//! The bridged switches as one handler. Matter's own chain of handlers is fixed at compile time;
//! the devices selected for it are only known when the adapter starts, so one handler looks the
//! endpoint up in a list and passes the call on.

use core::pin::Pin;

use embassy_futures::select::select_slice;
use rs_matter::dm::clusters::app::on_off::{self, NoLevelControl, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::desc::{self, ClusterHandler as _};
use rs_matter::dm::{
    Handler, HandlerContext, InvokeContext, InvokeReply, LifecycleOp, MatchContext,
    NonBlockingHandler, ReadContext, ReadReply, WriteContext,
};
use rs_matter::error::{Error, ErrorCode};

use crate::device::{BridgedHandler, SwitchHooks};

pub struct Slot<'a> {
    pub endpoint: u16,
    pub desc: desc::HandlerAdaptor<desc::DescHandler<'static>>,
    pub on_off: on_off::HandlerAdaptor<&'a OnOffHandler<'a, &'a SwitchHooks, NoLevelControl>>,
    pub bridged: rs_matter::dm::clusters::decl::bridged_device_basic_information::HandlerAdaptor<
        BridgedHandler,
    >,
}

pub struct Switches<'a> {
    pub slots: Vec<Slot<'a>>,
}

impl<'a> Switches<'a> {
    fn slot(&self, endpoint: u16) -> Option<&Slot<'a>> {
        self.slots.iter().find(|slot| slot.endpoint == endpoint)
    }
}

const DESC: u32 = desc::DescHandler::CLUSTER.id;
const BRIDGED: u32 = BridgedHandler::CLUSTER.id;
const ON_OFF: u32 = <SwitchHooks as OnOffHooks>::CLUSTER.id;

impl Handler for Switches<'_> {
    fn read(&self, ctx: impl ReadContext, reply: impl ReadReply) -> Result<(), Error> {
        let attr = ctx.attr();
        let (endpoint, cluster) = (attr.endpoint_id, attr.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        match cluster {
            DESC => slot.desc.read(ctx, reply),
            BRIDGED => slot.bridged.read(ctx, reply),
            ON_OFF => slot.on_off.read(ctx, reply),
            _ => Err(ErrorCode::ClusterNotFound.into()),
        }
    }

    fn write(&self, ctx: impl WriteContext) -> Result<(), Error> {
        let attr = ctx.attr();
        let (endpoint, cluster) = (attr.endpoint_id, attr.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        match cluster {
            DESC => slot.desc.write(ctx),
            BRIDGED => slot.bridged.write(ctx),
            ON_OFF => slot.on_off.write(ctx),
            _ => Err(ErrorCode::ClusterNotFound.into()),
        }
    }

    fn invoke(&self, ctx: impl InvokeContext, reply: impl InvokeReply) -> Result<(), Error> {
        let cmd = ctx.cmd();
        let (endpoint, cluster) = (cmd.endpoint_id, cmd.cluster_id);
        let slot = self.slot(endpoint).ok_or(ErrorCode::EndpointNotFound)?;
        match cluster {
            DESC => slot.desc.invoke(ctx, reply),
            BRIDGED => slot.bridged.invoke(ctx, reply),
            ON_OFF => slot.on_off.invoke(ctx, reply),
            _ => Err(ErrorCode::ClusterNotFound.into()),
        }
    }

    fn bump_dataver(&self, ctx: impl MatchContext) {
        let (Some(endpoint), Some(cluster)) = (ctx.endpt(), ctx.cluster()) else {
            return;
        };
        let Some(slot) = self.slot(endpoint) else {
            return;
        };
        match cluster {
            DESC => slot.desc.bump_dataver(ctx),
            BRIDGED => slot.bridged.bump_dataver(ctx),
            ON_OFF => slot.on_off.bump_dataver(ctx),
            _ => {}
        }
    }

    fn lifecycle(&self, ctx: impl HandlerContext, op: LifecycleOp) -> Result<(), Error> {
        // A broadcast: every slot hears it, and the first failure is the one that is reported.
        let mut result = Ok(());
        for slot in &self.slots {
            let one = slot.on_off.lifecycle(&ctx, op);
            result = result.and(one);
        }
        result
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        // Every slot has its own background work (persisting, following the home).
        let mut runs: Vec<_> = self
            .slots
            .iter()
            .map(|slot| Box::pin(slot.on_off.run(&ctx)))
            .collect();
        // With no slot this waits forever, as a handler without background work should.
        select_slice(Pin::new(runs.as_mut_slice())).await.0
    }
}

impl NonBlockingHandler for Switches<'_> {}
