//! Adapter: Postgres behind the ports of sentry mode and the snapshots.

mod assets;
mod device_keys;
mod exposure;
mod history;
mod notification_settings;
mod plugin_texts;
mod preheat;
mod receiver_key;
mod rules;
mod sentry_settings;
mod shc_store;
mod snapshots;
mod unrecognized_events;
mod watchdog;

pub use assets::PostgresAssetsRepository;
pub use device_keys::{DeviceKeyRow, PostgresDeviceKeysRepository};
pub use exposure::PostgresExposureStore;
pub use history::PostgresHistoryStore;
pub use notification_settings::PostgresNotificationStore;
pub use plugin_texts::PostgresPluginTextsRepository;
pub use preheat::PostgresPreheatStore;
pub use receiver_key::PostgresReceiverKey;
pub use rules::PostgresRulesStore;
pub use sentry_settings::PostgresSettingsRepository;
pub use shc_store::PostgresShcStore;
pub use snapshots::PostgresSnapshotRepository;
pub use unrecognized_events::{
    PostgresUnrecognizedEvents, StoredUnrecognizedEvent, UnrecognizedEventRow,
};
pub use watchdog::PostgresWatchdogStore;

/// Part of a schema's name that no other test gets, not even one that starts at the same moment.
#[cfg(test)]
pub(crate) fn unique_name() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{nanos}_{}_{number}", std::process::id())
}
