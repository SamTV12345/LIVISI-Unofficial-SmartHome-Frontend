//! The driving port: reading the devices' radio packets as the controller.
//!
//! The receiver board is a dumb bridge — it hands the raw packets the devices send
//! to the gateway and sends back what the gateway wants on air — so all of the
//! controller logic (framing, crypto, inclusion, device types) lives in the engine
//! that implements this port. The gateway defines only the interface; the engine,
//! reconstructed from the original hub and kept out of the public repository, is
//! handed in at startup (see `api::run`). Without it the gateway builds and runs
//! normally; it just records what it hears instead of acting on it.

use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::store::ShcStore;

/// What is known about a packet besides its bytes.
#[derive(Debug, Clone)]
pub struct PacketMeta {
    /// Signal strength of the recording this packet came from, when the board
    /// reported it (only for the first packet of a recording).
    pub dbm: Option<i16>,
    /// When it was heard.
    pub at: DateTime<Utc>,
    /// The 16-bit sync word the packet was heard on, when known.
    pub sync: Option<[u8; 2]>,
}

/// Something the engine made of a packet, for the rest of the gateway to act on.
///
/// Deliberately small; it grows as the engine learns to do more (inclusion,
/// commands, per-device-type state). New variants may be added, so match with a
/// wildcard arm.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum ProtocolEvent {
    /// A device made itself known by its address (e.g. during inclusion).
    DeviceSeen { address: String },
    /// A device finished pairing: it is now ours, at this address, with this SGTIN. The gateway
    /// surfaces it to the UI as a found device, the same way an SHC would, so it can be named and
    /// added. Raised once per pairing, unlike `DeviceSeen`, which repeats for every packet heard.
    ///
    /// `device_type` is the device's own type as it announced it in the inclusion request (e.g.
    /// `PSS` for a pluggable switch), or empty when it could not be read. With it the gateway lists
    /// the device the way the original app does — a typed device with a control — instead of a bare
    /// radio address.
    DevicePaired {
        address: String,
        sgtin: String,
        device_type: String,
    },
    /// A device reported a new state, decoded to a capability and value.
    StateChanged {
        address: String,
        capability: String,
        value: String,
    },
}

/// The result of handling one packet.
#[derive(Debug, Clone, Default)]
pub struct PacketOutcome {
    /// A short human-readable description when the packet could be understood,
    /// shown next to the packet in the receiver view. `None` when it could not.
    pub decoded: Option<String>,
    /// Events for the gateway to apply.
    pub events: Vec<ProtocolEvent>,
    /// Raw frames the gateway should send back on air, in order — e.g. a
    /// NetworkAccept during inclusion. Empty for a packet that needs no answer.
    pub outbound: Vec<Vec<u8>>,
}

/// The gateway's controller brain for the radio side: it turns the raw packets a
/// receiver board hands over into things the gateway understands. The actual
/// framing, decryption and device knowledge live in the implementation, which is
/// supplied at startup.
///
/// `on_packet` is called from the receiver's packet path and must not block.
#[async_trait::async_trait]
pub trait DeviceProtocol: Send + Sync {
    /// Handle one raw device packet heard on air.
    fn on_packet(&self, packet: &[u8], meta: &PacketMeta) -> PacketOutcome;

    /// Called once at startup, before any packets, with the persistence port.
    /// A protocol that needs to remember things (the gateway's network key, the
    /// device keys, the paired devices) loads them here so that `on_packet` stays
    /// synchronous. The default keeps no state and ignores it.
    async fn prepare(&self, _store: Arc<dyn ShcStore>) {}

    /// Turn pairing mode on or off. In pairing mode the gateway listens for an
    /// inclusion request on air, reads the device's SGTIN from it, and — if that
    /// device's key is on file — pairs it; the user just factory-resets whichever
    /// device they want. Returns whether the gateway can pair at all (false for the
    /// open-source build, or before the network key is ready). Nothing to pre-select.
    async fn set_pairing(&self, _on: bool) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    struct FirstByte;

    impl DeviceProtocol for FirstByte {
        fn on_packet(&self, packet: &[u8], _meta: &PacketMeta) -> PacketOutcome {
            match packet.first() {
                Some(&address) => PacketOutcome {
                    decoded: Some(format!("device {address:#04x}")),
                    events: vec![ProtocolEvent::DeviceSeen {
                        address: format!("{address:#04x}"),
                    }],
                    ..Default::default()
                },
                None => PacketOutcome::default(),
            }
        }
    }

    #[test]
    fn an_engine_can_be_used_behind_the_trait_object() {
        let engine: Arc<dyn DeviceProtocol> = Arc::new(FirstByte);
        let meta = PacketMeta {
            dbm: Some(-60),
            at: Utc::now(),
            sync: None,
        };
        let outcome = engine.on_packet(&[0x2a, 0x01], &meta);
        assert_eq!(outcome.decoded.as_deref(), Some("device 0x2a"));
        assert_eq!(outcome.events.len(), 1);

        assert!(engine.on_packet(&[], &meta).decoded.is_none());
    }
}
