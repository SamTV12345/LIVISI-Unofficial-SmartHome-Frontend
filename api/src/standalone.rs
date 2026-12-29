//! Standalone mode: the gateway is the controller, so the radio engine's events
//! are what keep the home fresh. In proxy mode the SHC's websocket does that
//! (see `crate::ingest`); the two never run together on the same home.
//!
//! Today this marks a paired device reachable when it is heard on air, so the
//! UI shows which of your own devices are alive. The engine does not yet decode
//! the operation payload into a capability and value — its `StateChanged`
//! carries the raw payload — so no per-capability value is applied here yet.
//! When the engine decodes it, the decoded capability and value arrive on the
//! same `StateChanged` and are applied in this same loop.

use livisi_home::application::HomeService;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::shc_protocol::ProtocolEvent;

/// Consumes the engine's events and applies them to the home. Returns the task
/// handle; dropping the sender ends the loop.
pub fn spawn(
    mut events: mpsc::UnboundedReceiver<ProtocolEvent>,
    home: HomeService,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            let address = match &event {
                ProtocolEvent::DeviceSeen { address } => address,
                ProtocolEvent::StateChanged { address, .. } => address,
                // `ProtocolEvent` is non-exhaustive: a variant we do not handle
                // yet is ignored rather than guessed at.
                _ => continue,
            };
            let became_reachable = home.state().write(|home| home.mark_device_heard(address));
            if became_reachable {
                log::info!("Radio device {address} is now reachable");
            }
        }
    })
}
