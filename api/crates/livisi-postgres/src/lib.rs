//! Adapter: Postgres behind the ports of sentry mode and the snapshots.

mod assets;
mod exposure;
mod plugin_texts;
mod sentry_settings;
mod snapshots;

pub use assets::PostgresAssetsRepository;
pub use exposure::PostgresExposureStore;
pub use plugin_texts::PostgresPluginTextsRepository;
pub use sentry_settings::PostgresSettingsRepository;
pub use snapshots::PostgresSnapshotRepository;
