//! Standalone mode: the gateway is the controller, so the radio engine's events
//! are what keep the home fresh. In proxy mode the SHC's websocket does that
//! (see `crate::ingest`); the two never run together on the same home.
//!
//! A finished pairing is announced to the UI as a `DeviceFound` event, the same
//! shape the SHC's websocket sends, so the "add device" flow shows the device and
//! can name and add it without knowing the gateway runs standalone. A device heard
//! on air is marked reachable, so the UI shows which of your own devices are alive.
//! The engine does not yet decode the operation payload into a capability and value
//! — its `StateChanged` carries the raw payload — so no per-capability value is
//! applied here yet; when it does, the decoded capability and value arrive on the
//! same `StateChanged` and are applied in this same loop.

use livisi_home::application::HomeService;
use livisi_home::domain::socket_event::SocketEvent;
use serde_json::json;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::shc_protocol::ProtocolEvent;
use crate::web::ws::LiveFeed;

/// Consumes the engine's events and applies them to the home, and tells the UI of
/// a finished pairing. Returns the task handle; dropping the sender ends the loop.
pub fn spawn(
    mut events: mpsc::UnboundedReceiver<ProtocolEvent>,
    home: HomeService,
    live: LiveFeed,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            match &event {
                ProtocolEvent::DevicePaired {
                    address,
                    sgtin,
                    device_type,
                } => {
                    log::info!("Radio device {address} paired ({sgtin}, type {device_type:?})");
                    announce_found(&live, address, sgtin, device_type);
                }
                ProtocolEvent::DeviceSeen { address }
                | ProtocolEvent::StateChanged { address, .. } => {
                    let became_reachable =
                        home.state().write(|home| home.mark_device_heard(address));
                    if became_reachable {
                        log::info!("Radio device {address} is now reachable");
                    }
                }
                // `ProtocolEvent` is non-exhaustive: a variant we do not handle yet is ignored
                // rather than guessed at.
                _ => {}
            }
        }
    })
}

/// Sends the UI a `DeviceFound` for a freshly paired device, the same shape the SHC's websocket
/// sends, so the add-device flow can show and add it. The device is identified by its radio
/// address; its SGTIN is the serial number the list shows and the include sends back; `device_type`
/// (e.g. "PSS"), when known, lets the wizard show the right product rather than an unknown device.
fn announce_found(live: &LiveFeed, address: &str, sgtin: &str, device_type: &str) {
    let mut data = json!({ "id": address, "serialNumber": sgtin });
    if !device_type.is_empty() {
        data["type"] = json!(device_type);
    }
    let event: Result<SocketEvent, _> = serde_json::from_value(json!({
        "type": "DeviceFound",
        "source": format!("/device/{address}"),
        "timestamp": chrono::Utc::now().to_rfc3339(),
        "data": data,
    }));
    match event {
        Ok(event) => live.send(&event),
        // The shape is fixed, so this cannot happen; never panic the event loop over it.
        Err(err) => log::error!("Could not build the DeviceFound event: {err}"),
    }
}
