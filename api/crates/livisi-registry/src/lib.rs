//! Home registry bounded context.
//!
//! Keeps the gateway's picture of the home: devices, their locations and
//! capability states, messages and interactions. The SHC feeds it with
//! snapshots (a refresh) and a stream of changes; the registry applies them
//! and tells the rest of the system what happened in domain terms through
//! the events in [`events`]. It knows nothing about who listens.

pub mod data;
pub mod events;
pub mod registry;

pub use data::{CapabilitiesStore, Data, DeviceStore};
pub use events::{BatteryLow, ConfigRefreshed, ContactChanged, RegistryEvent, SmokeAlarmRaised};
pub use registry::Registry;
