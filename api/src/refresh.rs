//! Pulling the SHC's current configuration into the registry.

use livisi_events::EventBus;
use livisi_registry::{ConfigRefreshed, Registry};
use livisi_shc::{ShcApi, ShcClient};

/// Logs in again, reloads everything from the SHC and announces the refresh,
/// so snapshots can be taken. Failures are logged, never fatal: a broken or
/// unreachable SHC must not take the gateway down, and the next run tries
/// again.
pub async fn refresh_and_announce(
    client: &ShcClient,
    shc: &ShcApi,
    registry: &Registry,
    bus: &EventBus,
) {
    log::info!("Doing db initialization");

    if let Err(err) = client.authenticate().await {
        log::error!(
            "Could not log in to the SHC, keeping the cached data: {}",
            err
        );
        return;
    }

    refresh_registry(shc, registry).await;

    let device_count = registry.read(|data| data.devices.len());
    if let Err(err) = bus.publish(&ConfigRefreshed { device_count }).await {
        log::error!("Could not announce the refresh: {}", err);
    }
}

async fn refresh_registry(shc: &ShcApi, registry: &Registry) {
    // Refresh each resource independently. A transient upstream failure
    // (network blip, firmware update returning garbage, etc.) must not crash
    // the gateway nor wipe the cache: on error we log and keep whatever was
    // cached before, then retry on the next tick.
    macro_rules! refresh {
        ($fetch:expr, $setter:ident, $label:literal) => {
            match $fetch.await {
                Ok(value) => registry.write(|data| data.$setter(value)),
                Err(err) => log::error!(
                    "Failed to refresh {} from Livisi, keeping cached data: {}",
                    $label,
                    err
                ),
            }
        };
    }

    // Devices must be refreshed before the joins below (locations,
    // capabilities, capability states all attach onto the device map).
    refresh!(shc.devices.get_devices(), set_devices, "devices");
    refresh!(
        shc.capabilities.get_capabilities(),
        set_capabilities,
        "capabilities"
    );
    refresh!(shc.locations.get_locations(), set_locations, "locations");
    refresh!(
        shc.capabilities.get_all_capability_states(),
        set_capabilities_state,
        "capability states"
    );
    refresh!(
        shc.user_storage.get_user_storage(),
        set_user_storage,
        "user storage"
    );
    refresh!(shc.status.get_status(), set_status, "status");
    refresh!(shc.messages.get_messages(), set_messages, "messages");
    refresh!(shc.email.get_email_settings(), set_email, "email settings");
    refresh!(
        shc.interaction.get_interaction(),
        set_interactions,
        "interactions"
    );
}
