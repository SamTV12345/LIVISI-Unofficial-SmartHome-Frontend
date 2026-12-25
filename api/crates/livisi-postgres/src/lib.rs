//! Adapter: Postgres behind the ports of sentry mode and the snapshots.

mod assets;
mod device_keys;
mod exposure;
mod notification_settings;
mod plugin_texts;
mod receiver_key;
mod sentry_settings;
mod shc_store;
mod snapshots;
mod unrecognized_events;

pub use assets::PostgresAssetsRepository;
pub use device_keys::{DeviceKeyRow, PostgresDeviceKeysRepository};
pub use exposure::PostgresExposureStore;
pub use notification_settings::PostgresNotificationStore;
pub use plugin_texts::PostgresPluginTextsRepository;
pub use receiver_key::PostgresReceiverKey;
pub use sentry_settings::PostgresSettingsRepository;
pub use shc_store::PostgresShcStore;
pub use snapshots::PostgresSnapshotRepository;
pub use unrecognized_events::{
    PostgresUnrecognizedEvents, StoredUnrecognizedEvent, UnrecognizedEventRow,
};
