//! Adapter: Postgres behind the ports of sentry mode and the snapshots.

mod sentry_settings;
mod snapshots;

pub use sentry_settings::PostgresSettingsRepository;
pub use snapshots::PostgresSnapshotRepository;
