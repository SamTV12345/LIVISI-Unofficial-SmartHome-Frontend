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
/// What arming an inclusion did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmOutcome {
    /// The gateway is now armed; the user can factory-reset the device.
    Armed,
    /// No device key is on file for that SGTIN, so the device cannot be paired.
    UnknownDevice,
    /// The gateway cannot pair right now — it has no network key yet, or this build
    /// has no engine.
    NotReady,
}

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

    /// Arm the gateway to pair the device with this SGTIN (as it appears in the key
    /// list). The user then factory-resets that device and it is paired when it
    /// announces itself. The default build cannot pair.
    async fn arm(&self, _sgtin: &str) -> ArmOutcome {
        ArmOutcome::NotReady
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
        };
        let outcome = engine.on_packet(&[0x2a, 0x01], &meta);
        assert_eq!(outcome.decoded.as_deref(), Some("device 0x2a"));
        assert_eq!(outcome.events.len(), 1);

        assert!(engine.on_packet(&[], &meta).decoded.is_none());
    }
}
