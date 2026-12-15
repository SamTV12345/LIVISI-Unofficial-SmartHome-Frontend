//! Snapshots: a supporting subdomain.
//!
//! After every refresh from the controller the gateway's configuration is
//! kept, so a broken or empty controller can be restored from the last good
//! state (`--restore`). Which configuration, and where the snapshots are
//! kept, are ports ([`ConfigStore`], [`SnapshotRepository`]).

mod service;

pub use service::{ConfigStore, SnapshotRepository, Snapshots};
