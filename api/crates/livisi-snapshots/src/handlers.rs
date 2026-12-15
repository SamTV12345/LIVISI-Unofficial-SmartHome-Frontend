//! What snapshots does when the registry reports something.

use livisi_events::{EventBus, HandlerError};

use crate::inbound::ConfigRefreshed;
use crate::service::Snapshots;

pub const SAVE_ON_CONFIG_REFRESHED: &str = "snapshots.save_on_config_refreshed";

pub fn subscribe(bus: &EventBus, snapshots: Snapshots) {
    bus.subscribe::<ConfigRefreshed, _, _>(SAVE_ON_CONFIG_REFRESHED, move |_, _| {
        let snapshots = snapshots.clone();
        async move {
            match snapshots.save_current().await {
                Ok(true) => log::info!("Saved a config snapshot."),
                Ok(false) => log::warn!("Skipping config snapshot: nothing to export."),
                Err(err) => return Err(HandlerError::retry(err)),
            }
            Ok(())
        }
    });
}
