//! Adapter crate: will let the devices selected for HomeKit be paired into Apple Home over the
//! classic HomeKit Accessory Protocol (HAP), which (unlike Matter) needs no Home Hub to pair.
//!
//! Built up in small, independently-testable steps (see this crate's commit history / the
//! project's task list for the plan). Step 1 is [`tlv`]: HAP's TLV8 wire format, which every
//! later step (pairing, configuration) sits on top of.

pub mod device;
pub mod mdns;
#[cfg(test)]
mod memory;
pub mod model;
pub mod pairing;
pub mod server;
pub mod srp;
pub mod store;
pub mod tlv;
pub mod transport;
