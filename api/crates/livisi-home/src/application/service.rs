//! The use cases of the home. Everything the outside can ask of the home, or
//! tell it, goes through here; the controller, the event bus and the clock are
//! reached only through ports.

use std::sync::Arc;

use chrono::Utc;
use serde_json::Value;

use crate::application::ports::{Controller, ControllerError, ControllerResult, HomeEvents};
use crate::application::state::HomeState;
use crate::domain::Home;
use crate::domain::action::{ActionPost, ActionPostResponse};
use crate::domain::capability::{CapabilityResponse, CapabilityStateResponse, CapabilityTempData};
use crate::domain::device::{DeviceResponse, DeviceStateResponse};
use crate::domain::email::{EmailAPI, EmailResponse};
use crate::domain::events::{ConfigRefreshed, HomeEvent};
use crate::domain::hash::HashResponse;
use crate::domain::home_setup::HomeSetupResponse;
use crate::domain::interaction::InteractionResponse;
use crate::domain::livisi_response_type::LivisResponseType;
use crate::domain::location::LocationResponse;
use crate::domain::message::{MessageRead, MessageResponse};
use crate::domain::relationship::RelationshipResponse;
use crate::domain::socket_event::SocketEvent;
use crate::domain::status::StatusResponse;
use crate::domain::sun::{self, SunTimes};
use crate::domain::unmount_service::USBStatus;
use crate::domain::user::UserResponse;

/// Why the sun times could not be given.
#[derive(Debug)]
pub enum SunTimesError {
    Controller(ControllerError),
    /// The home setup has a location nobody can read.
    UnreadableLocation(String),
}

#[derive(Clone)]
pub struct HomeService {
    controller: Arc<dyn Controller>,
    state: HomeState,
}

impl HomeService {
    pub fn new(controller: Arc<dyn Controller>, state: HomeState) -> Self {
        Self { controller, state }
    }

    pub fn state(&self) -> &HomeState {
        &self.state
    }

    /// Reads the home as the gateway knows it. Keep it short: it blocks writers.
    pub fn read<R>(&self, read: impl FnOnce(&Home) -> R) -> R {
        self.state.read(read)
    }

    // --- What the gateway has cached -------------------------------------

    /// What an event of the controller meant for the home.
    pub fn apply_controller_event(&self, event: &mut SocketEvent) -> Vec<HomeEvent> {
        self.state.apply_socket_event(event)
    }

    pub fn is_classic_controller(&self) -> bool {
        self.state.is_classic_controller()
    }

    // --- Refreshing the cache --------------------------------------------

    /// Logs in again, reloads everything from the controller and announces the
    /// refresh. Failures are logged, never fatal: an unreachable controller
    /// must not take the gateway down, and the next run tries again.
    pub async fn refresh(&self, events: &dyn HomeEvents) {
        log::info!("Refreshing the home from the controller");
        if let Err(err) = self.controller.authenticate().await {
            log::error!(
                "Could not log in to the SHC, keeping the cached data: {}",
                err
            );
            return;
        }
        self.reload().await;

        let device_count = self.state.read(|home| home.devices.len());
        let announcement = HomeEvent::ConfigRefreshed(ConfigRefreshed { device_count });
        if let Err(err) = events.publish(&announcement).await {
            log::error!("Could not announce the refresh: {}", err);
        }
    }

    async fn reload(&self) {
        // Each resource on its own: a transient failure must not wipe the
        // cache, so on error we keep what was cached and try again next time.
        macro_rules! reload {
            ($fetch:expr, $setter:ident, $label:literal) => {
                match $fetch.await {
                    Ok(value) => self.state.write(|home| home.$setter(value)),
                    Err(err) => log::error!(
                        "Failed to refresh {} from Livisi, keeping cached data: {}",
                        $label,
                        err
                    ),
                }
            };
        }

        // Devices first: locations and capabilities attach onto the device map.
        reload!(self.controller.devices(), set_devices, "devices");
        reload!(
            self.controller.capabilities(),
            set_capabilities,
            "capabilities"
        );
        reload!(self.controller.locations(), set_locations, "locations");
        reload!(
            self.controller.capability_states(),
            set_capabilities_state,
            "capability states"
        );
        reload!(
            self.controller.user_storage(),
            set_user_storage,
            "user storage"
        );
        reload!(self.controller.status(), set_status, "status");
        reload!(self.controller.messages(), set_messages, "messages");
        reload!(
            self.controller.email_settings(),
            set_email,
            "email settings"
        );
        reload!(
            self.controller.interactions(),
            set_interactions,
            "interactions"
        );
    }

    // --- Questions that go to the controller -----------------------------

    pub async fn status(&self) -> ControllerResult<StatusResponse> {
        self.controller.status().await
    }

    pub async fn users(&self) -> ControllerResult<UserResponse> {
        self.controller.users().await
    }

    pub async fn device_states(&self) -> ControllerResult<DeviceStateResponse> {
        self.controller.device_states().await
    }

    pub async fn hash(&self) -> ControllerResult<HashResponse> {
        self.controller.hash().await
    }

    /// Installs the driver of a product, as the original app does before a device of it is added.
    pub async fn install_product(&self, product_type: String) -> ControllerResult<Value> {
        self.controller.install_product(product_type).await
    }

    pub async fn products(&self) -> ControllerResult<Value> {
        self.controller.products().await
    }

    pub async fn relationships(&self) -> ControllerResult<Vec<RelationshipResponse>> {
        self.controller.relationships().await
    }

    pub async fn home_setup(&self) -> ControllerResult<HomeSetupResponse> {
        self.controller.home_setup().await
    }

    /// Writes the home setup (name, country, size of the home …) to the controller.
    pub async fn update_home_setup(&self, setup: HomeSetupResponse) -> ControllerResult<u16> {
        self.controller.update_home_setup(&setup).await
    }

    pub async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse> {
        self.controller.capability_states().await
    }

    /// Renames a capability and takes over the controller's new capability list.
    pub async fn rename_capability(&self, id: String, name: String) -> ControllerResult<()> {
        self.controller.rename_capability(id, name).await?;
        match self.controller.capabilities().await {
            Ok(refreshed) => self.state.write(|home| home.set_capabilities(refreshed)),
            Err(err) => log::error!(
                "Renamed a capability but could not refresh the cached list: {}",
                err
            ),
        }
        Ok(())
    }

    pub async fn capabilities(&self) -> ControllerResult<CapabilityResponse> {
        self.controller.capabilities().await
    }

    pub async fn historic_data(
        &self,
        path_and_query: &str,
    ) -> ControllerResult<Vec<CapabilityTempData>> {
        self.controller.historic_data(path_and_query).await
    }

    pub async fn usb_status(&self) -> ControllerResult<LivisResponseType<USBStatus>> {
        self.controller.usb_status().await
    }

    pub async fn unmount_usb_storage(&self) -> ControllerResult<()> {
        self.controller.unmount_usb_storage().await
    }

    pub async fn interactions(&self) -> ControllerResult<Vec<InteractionResponse>> {
        self.controller.interactions().await
    }

    pub async fn interaction(&self, id: String) -> ControllerResult<InteractionResponse> {
        self.controller.interaction(id).await
    }

    pub async fn trigger_interaction(&self, id: String) -> ControllerResult<Value> {
        self.controller.trigger_interaction(id).await
    }

    pub async fn email_settings(&self) -> ControllerResult<EmailAPI> {
        self.controller.email_settings().await
    }

    pub async fn test_email(&self) -> ControllerResult<EmailResponse> {
        self.controller.test_email().await
    }

    // --- Messages ----------------------------------------------------------

    pub async fn messages(&self) -> ControllerResult<Vec<MessageResponse>> {
        self.controller.messages().await
    }

    pub async fn message(&self, id: String) -> ControllerResult<MessageResponse> {
        self.controller.message(id).await
    }

    pub async fn delete_message(&self, id: String) -> ControllerResult<bool> {
        self.controller.delete_message(id).await
    }

    pub async fn mark_message_read(&self, id: String, read: bool) -> ControllerResult<bool> {
        self.controller
            .mark_message_read(id, MessageRead { read })
            .await
    }

    // --- Rooms ------------------------------------------------------------

    /// The controller's rooms as they are now, not the cache.
    pub async fn locations_now(&self) -> ControllerResult<Vec<LocationResponse>> {
        self.controller.locations().await
    }

    /// The controller's devices as they are now, not the cache.
    pub async fn devices_now(&self) -> ControllerResult<DeviceResponse> {
        self.controller.devices().await
    }

    /// Takes over the controller's rooms, after rooms were made or devices moved.
    pub async fn refresh_locations(&self) {
        match self.controller.locations().await {
            Ok(refreshed) => self.state.write(|home| home.set_locations(refreshed)),
            Err(err) => log::error!(
                "Changed a room but could not refresh the cached list: {}",
                err
            ),
        }
    }

    pub async fn location(&self, id: String) -> ControllerResult<LocationResponse> {
        self.controller.location(id).await
    }

    pub async fn create_location(
        &self,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.controller.create_location(location).await
    }

    pub async fn update_location(
        &self,
        id: String,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.controller.update_location(id, location).await
    }

    pub async fn delete_location(&self, id: String) -> ControllerResult<LocationResponse> {
        self.controller.delete_location(id).await
    }

    // --- Commands -----------------------------------------------------------

    pub async fn post_action(
        &self,
        action: ActionPost,
    ) -> ControllerResult<LivisResponseType<ActionPostResponse>> {
        self.controller.post_action(action).await
    }

    /// Changes an interaction and takes over the controller's new list.
    pub async fn update_interaction(&self, id: String, body: Value) -> ControllerResult<Value> {
        let response = self.controller.update_interaction(id, body).await?;
        self.refresh_interactions().await;
        Ok(response)
    }

    /// Creates a scenario and takes over the controller's new list.
    pub async fn create_interaction(&self, body: Value) -> ControllerResult<Value> {
        let response = self.controller.create_interaction(body).await?;
        self.refresh_interactions().await;
        Ok(response)
    }

    /// Removes a scenario from the controller and the cached list.
    pub async fn delete_interaction(&self, id: String) -> ControllerResult<Value> {
        let response = self.controller.delete_interaction(id).await?;
        self.refresh_interactions().await;
        Ok(response)
    }

    async fn refresh_interactions(&self) {
        match self.controller.interactions().await {
            Ok(refreshed) => self.state.write(|home| home.set_interactions(refreshed)),
            Err(err) => log::error!(
                "Changed an interaction but could not refresh the cached list: {}",
                err
            ),
        }
    }

    /// Stores a device's settings and takes over the controller's new device list.
    pub async fn update_device(&self, id: String, body: Value) -> ControllerResult<Value> {
        let response = self.controller.update_device(id, body).await?;
        self.refresh_devices().await;
        Ok(response)
    }

    /// Adds a device the controller found and takes over its new device list.
    pub async fn create_device(&self, body: Value) -> ControllerResult<Value> {
        let response = self.controller.create_device(body).await?;
        self.refresh_devices().await;
        Ok(response)
    }

    /// Removes a device from the controller and from the cached list.
    pub async fn delete_device(&self, id: String) -> ControllerResult<Value> {
        let response = self.controller.delete_device(id.clone()).await?;
        self.state.write(|home| home.remove_device(&id));
        Ok(response)
    }

    async fn refresh_devices(&self) {
        match self.controller.devices().await {
            Ok(refreshed) => self.state.write(|home| home.set_devices(refreshed)),
            Err(err) => log::error!(
                "Changed a device but could not refresh the cached list: {}",
                err
            ),
        }
    }

    /// Hands the e-mail settings to the controller. Only what it accepted may
    /// end up in the cache. Returns the status the controller answered with.
    pub async fn update_email_settings(&self, email: EmailAPI) -> ControllerResult<u16> {
        let status = self.controller.update_email_settings(&email).await?;
        if (200..300).contains(&status) {
            self.state.write(|home| home.set_email(email));
        }
        Ok(status)
    }

    // --- Sun --------------------------------------------------------------

    pub async fn sun_times(&self) -> Result<SunTimes, SunTimesError> {
        let setup = self
            .controller
            .home_setup()
            .await
            .map_err(SunTimesError::Controller)?;
        let geo_location = setup.config.geo_location;
        sun::sun_times(&geo_location, Utc::now())
            .ok_or(SunTimesError::UnreadableLocation(geo_location))
    }
}
