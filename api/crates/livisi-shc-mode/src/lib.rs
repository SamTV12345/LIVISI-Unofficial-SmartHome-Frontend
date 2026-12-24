//! The gateway's SHC-mode ports.
//!
//! When a radio receiver is connected, the gateway acts as the controller (SHC)
//! for the devices. The receiver board is a dumb WLAN↔Homematic bridge, so all of
//! the controller logic — framing, crypto, inclusion, device types — lives in the
//! engine. The engine is reconstructed from the original hub and kept out of the
//! public repository; it is handed in at startup (see `api::run`).
//!
//! This crate holds only the interfaces between the engine and the rest of the
//! gateway, with no I/O of its own:
//!   * [`protocol`] — the driving port the engine implements ([`protocol::DeviceProtocol`]);
//!   * [`store`] — the driven port the engine needs for what it must not forget
//!     ([`store::ShcStore`]), implemented by an adapter (`livisi-postgres`).
//!
//! `api` re-exports both as `api::shc_protocol` and `api::shc_store`.

pub mod protocol;
pub mod store;
