//! Snapshots bounded context.
//!
//! Stores the gateway's cached configuration as JSON in Postgres every time
//! the registry was refreshed from the SHC, so a broken or empty SHC can be
//! restored from the last known good state (`--restore`). It reacts to the
//! registry's events (see [`inbound`]) and reaches the configuration only
//! through the [`ConfigStore`] port.

pub mod handlers;
pub mod inbound;
pub mod repository;
pub mod service;

pub use handlers::subscribe;
pub use repository::SnapshotRepository;
pub use service::{ConfigStore, Snapshots};
