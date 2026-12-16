//! The plug socket as Matter sees it: an On/Off cluster whose switching goes to the gateway,
//! and whose state follows what the gateway reports.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rs_matter::dm::clusters::app::on_off::{EffectVariantEnum, OnOffHooks, OutOfBandMessage};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::{self, KeepActiveRequest};
use rs_matter::dm::clusters::decl::on_off as on_off_cluster;
use rs_matter::dm::{Cluster, Dataver, InvokeContext, ReadContext};
use rs_matter::error::Error;
use rs_matter::tlv::{TLVBuilderParent, Utf8StrBuilder};
use rs_matter::utils::sync::MaybeSend;
use rs_matter::utils::timers::{Duration as MatterDuration, Timer};
use rs_matter::with;

use crate::gateway::Gateway;

const POLL_EVERY: Duration = Duration::from_secs(3);

struct Shared {
    /// What the gateway reported last; `None` until the first answer, or when it cannot be reached.
    reported: Mutex<Option<bool>>,
    /// Matter calls `set_on_off` once while the handler is set up, with the persisted state.
    /// That is not a request from a user and must not reach the plug.
    armed: AtomicBool,
}

pub struct GatewayPlug {
    shared: Arc<Shared>,
    commands: Sender<bool>,
}

impl GatewayPlug {
    /// Starts the thread that talks to the gateway.
    pub fn start(gateway: Gateway, device_id: String) -> Self {
        let shared = Arc::new(Shared {
            reported: Mutex::new(None),
            armed: AtomicBool::new(false),
        });
        let (commands, inbox) = channel();
        let worker_shared = shared.clone();
        std::thread::spawn(move || work(&gateway, &device_id, &worker_shared, &inbox));
        Self { shared, commands }
    }
}

/// Alternates between executing switch commands and asking the gateway for the state.
fn work(gateway: &Gateway, device_id: &str, shared: &Shared, inbox: &Receiver<bool>) {
    loop {
        let command = match inbox.recv_timeout(POLL_EVERY) {
            Ok(on) => Some(on),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let plug = match gateway.read(device_id) {
            Ok(Some(plug)) => plug,
            Ok(None) => {
                log::warn!("Device {device_id} has no onState in the gateway's answer");
                *shared.reported.lock().unwrap_or_else(|e| e.into_inner()) = None;
                continue;
            }
            Err(err) => {
                log::warn!("The gateway cannot be reached: {err}");
                *shared.reported.lock().unwrap_or_else(|e| e.into_inner()) = None;
                continue;
            }
        };
        let mut on = plug.on;
        if let Some(wanted) = command {
            match gateway.switch(&plug, wanted) {
                Ok(()) => on = wanted,
                Err(err) => log::warn!("Switching the plug failed: {err}"),
            }
        }
        *shared.reported.lock().unwrap_or_else(|e| e.into_inner()) = Some(on);
    }
}

impl OnOffHooks for GatewayPlug {
    // A plain on/off device: no lighting attributes and only the three basic commands.
    const CLUSTER: Cluster<'static> = on_off_cluster::FULL_CLUSTER
        .with_revision(6)
        .with_features(0)
        .with_attrs(with!(required))
        .with_cmds(with!(
            on_off_cluster::CommandId::Off
                | on_off_cluster::CommandId::On
                | on_off_cluster::CommandId::Toggle
        ));

    fn set_on_off(&self, on: bool) {
        if self.shared.armed.load(Ordering::Acquire) {
            let _ = self.commands.send(on);
        }
    }

    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}

    async fn run<F: Fn(OutOfBandMessage) + MaybeSend>(&self, notify: F) {
        self.shared.armed.store(true, Ordering::Release);
        let mut told = None;
        loop {
            let reported = *self
                .shared
                .reported
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(on) = reported
                && told != Some(on)
            {
                told = Some(on);
                notify(OutOfBandMessage::Update(on));
            }
            Timer::after(MatterDuration::from_millis(500)).await;
        }
    }
}

/// The "Bridged Device Basic Information" cluster every bridged endpoint needs.
#[derive(Clone, Debug)]
pub struct BridgedHandler {
    dataver: Dataver,
}

impl BridgedHandler {
    pub const fn new(dataver: Dataver) -> Self {
        Self { dataver }
    }

    pub const fn adapt(self) -> bridged_device_basic_information::HandlerAdaptor<Self> {
        bridged_device_basic_information::HandlerAdaptor(self)
    }
}

impl bridged_device_basic_information::ClusterHandler for BridgedHandler {
    const CLUSTER: Cluster<'static> = bridged_device_basic_information::FULL_CLUSTER
        .with_features(0)
        .with_attrs(with!(required; bridged_device_basic_information::AttributeId::UniqueID))
        .with_cmds(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn reachable(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(true)
    }

    fn unique_id<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set("livisi-plug-1")?)
    }

    fn handle_keep_active(
        &self,
        _ctx: impl InvokeContext,
        _request: KeepActiveRequest<'_>,
    ) -> Result<(), Error> {
        Ok(())
    }
}
