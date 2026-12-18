//! A switch (plug socket, relay) as a bridged Matter endpoint: an On/Off cluster whose switching
//! goes to the home, and whose state follows what the home reports.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use rs_matter::dm::clusters::app::on_off::{EffectVariantEnum, OnOffHooks, OutOfBandMessage};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::{self, KeepActiveRequest};
use rs_matter::dm::clusters::decl::on_off as on_off_cluster;
use rs_matter::dm::{Cluster, Dataver, InvokeContext, ReadContext};
use rs_matter::error::Error;
use rs_matter::tlv::{TLVBuilderParent, Utf8StrBuilder};
use rs_matter::utils::sync::MaybeSend;
use rs_matter::utils::timers::{Duration as MatterDuration, Timer};
use rs_matter::with;
use tokio::sync::mpsc::UnboundedSender;

/// What the home last told about one switch, shared between the feed and Matter's thread.
#[derive(Default)]
pub struct Shared {
    /// `None` until the home has said anything.
    on: Mutex<Option<bool>>,
    reachable: AtomicBool,
    /// Matter calls `set_on_off` once while the handler is set up, with the state it persisted.
    /// That is not a request from a user and must not reach the device.
    armed: AtomicBool,
}

impl Shared {
    pub fn update(&self, on: bool, reachable: bool) {
        *self.on.lock().unwrap_or_else(PoisonError::into_inner) = Some(on);
        self.reachable.store(reachable, Ordering::Release);
    }

    fn on(&self) -> Option<bool> {
        *self.on.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The On/Off hooks of one switch.
pub struct SwitchHooks {
    shared: Arc<Shared>,
    commands: UnboundedSender<bool>,
}

impl SwitchHooks {
    pub fn new(shared: Arc<Shared>, commands: UnboundedSender<bool>) -> Self {
        Self { shared, commands }
    }
}

impl OnOffHooks for SwitchHooks {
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
            let reported = self.shared.on();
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

/// Matter allows 32 characters for a label.
fn label(name: &str) -> String {
    name.chars().take(32).collect()
}

/// The "Bridged Device Basic Information" cluster every bridged endpoint needs: who the device
/// is and whether it answers.
#[derive(Clone)]
pub struct BridgedHandler {
    dataver: Dataver,
    unique_id: String,
    name: String,
    shared: Arc<Shared>,
}

impl BridgedHandler {
    pub fn new(dataver: Dataver, unique_id: String, name: String, shared: Arc<Shared>) -> Self {
        Self {
            dataver,
            unique_id,
            name,
            shared,
        }
    }

    pub const fn adapt(self) -> bridged_device_basic_information::HandlerAdaptor<Self> {
        bridged_device_basic_information::HandlerAdaptor(self)
    }
}

impl bridged_device_basic_information::ClusterHandler for BridgedHandler {
    const CLUSTER: Cluster<'static> = bridged_device_basic_information::FULL_CLUSTER
        .with_features(0)
        .with_attrs(with!(
            required;
            bridged_device_basic_information::AttributeId::UniqueID
                | bridged_device_basic_information::AttributeId::NodeLabel
        ))
        .with_cmds(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    fn reachable(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(self.shared.reachable.load(Ordering::Acquire))
    }

    fn unique_id<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&self.unique_id)?)
    }

    fn node_label<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&label(&self.name))?)
    }

    fn handle_keep_active(
        &self,
        _ctx: impl InvokeContext,
        _request: KeepActiveRequest<'_>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_is_cut_at_32_characters_not_bytes() {
        assert_eq!(label(&"ä".repeat(40)).chars().count(), 32);
        assert_eq!(label("Lampe"), "Lampe");
    }

    #[test]
    fn what_the_home_reports_is_what_matter_reads() {
        let shared = Shared::default();
        assert_eq!(shared.on(), None);
        shared.update(true, false);
        assert_eq!(shared.on(), Some(true));
        assert!(!shared.reachable.load(Ordering::Acquire));
    }
}
