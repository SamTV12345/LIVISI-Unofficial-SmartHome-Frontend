//! The use cases of the home. Everything the outside can ask of the home, or
//! tell it, goes through here; the controller, the event bus and the clock are
//! reached only through ports.

use std::sync::Arc;

use chrono::Utc;
use serde_json::{Map, Value};

use crate::application::ports::{Controller, ControllerError, ControllerResult, HomeEvents};
use crate::application::state::HomeState;
use crate::domain::Home;
use crate::domain::action::{ActionPost, ActionPostResponse};
use crate::domain::capability::{CapabilityResponse, CapabilityStateResponse, CapabilityTempData};
use crate::domain::device::{DeviceResponse, DeviceStateResponse};
use crate::domain::email::{EmailAPI, EmailResponse};
use crate::domain::energy::{EnergyPoint, EnergyQuery};
use crate::domain::events::{ConfigRefreshed, HomeEvent};
use crate::domain::hash::HashResponse;
use crate::domain::home_setup::HomeSetupResponse;
use crate::domain::image::CameraImage;
use crate::domain::interaction::InteractionResponse;
use crate::domain::livisi_response_type::LivisResponseType;
use crate::domain::local_token::LocalTokenResponse;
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

    pub async fn local_tokens(&self) -> ControllerResult<Vec<LocalTokenResponse>> {
        self.controller.local_tokens().await
    }

    pub async fn home_setup(&self) -> ControllerResult<HomeSetupResponse> {
        self.controller.home_setup().await
    }

    /// Writes the home setup (name, country, size of the home …) to the controller.
    pub async fn update_home_setup(&self, setup: HomeSetupResponse) -> ControllerResult<()> {
        self.controller.update_home_setup(&setup).await
    }

    pub async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse> {
        self.controller.capability_states().await
    }

    pub async fn capability(&self, id: String) -> ControllerResult<Value> {
        self.controller.capability(id).await
    }

    /// Renames a capability and takes over the controller's new capability list.
    pub async fn rename_capability(&self, id: String, name: String) -> ControllerResult<()> {
        let changes = Map::from_iter([("name".to_string(), Value::String(name))]);
        self.configure_capability(id, changes).await
    }

    /// Changes settings of a capability and takes over the controller's new capability list.
    pub async fn configure_capability(
        &self,
        id: String,
        changes: Map<String, Value>,
    ) -> ControllerResult<()> {
        self.controller.configure_capability(id, changes).await?;
        self.refresh_capabilities().await;
        Ok(())
    }

    async fn refresh_capabilities(&self) {
        match self.controller.capabilities().await {
            Ok(refreshed) => self.state.write(|home| home.set_capabilities(refreshed)),
            Err(err) => log::error!("Could not refresh the cached capabilities: {}", err),
        }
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

    pub async fn energy_history(&self, query: &EnergyQuery) -> ControllerResult<Vec<EnergyPoint>> {
        self.controller.energy_history(query).await
    }

    pub async fn images(
        &self,
        camera: &str,
        page: u32,
        page_size: u32,
    ) -> ControllerResult<Vec<CameraImage>> {
        self.controller.images(camera, page, page_size).await
    }

    pub async fn image(&self, id: &str) -> ControllerResult<CameraImage> {
        self.controller.image(id).await
    }

    pub async fn delete_image(&self, id: &str) -> ControllerResult<()> {
        self.controller.delete_image(id).await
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

    pub async fn delete_message(&self, id: String) -> ControllerResult<()> {
        self.controller.delete_message(id).await
    }

    pub async fn mark_message_read(&self, id: String, read: bool) -> ControllerResult<()> {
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

    /// A device or room was added, removed or moved in the SHC itself, not
    /// through our own endpoints: the websocket only says "something about
    /// this id changed", never hands us the new full list, so pull both
    /// fresh from the controller instead of waiting for the next daily
    /// refresh.
    pub async fn refresh_devices_and_locations(&self) {
        self.refresh_devices().await;
        self.refresh_locations().await;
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
            Err(err) => {
                log::error!(
                    "Changed a device but could not refresh the cached list: {}",
                    err
                );
                return;
            }
        }
        // A new device brings capabilities of its own, which are listed apart from the devices.
        self.refresh_capabilities().await;
        // The list has no states in it, and a new device has none in the cache yet.
        match self.controller.capability_states().await {
            Ok(states) => self.state.write(|home| home.set_capabilities_state(states)),
            Err(err) => log::error!(
                "Refreshed the devices but not their states, keeping the known ones: {}",
                err
            ),
        }
    }

    /// Hands the e-mail settings to the controller. Only what it accepted may
    /// end up in the cache. Returns the status the controller answered with.
    pub async fn update_email_settings(&self, email: EmailAPI) -> ControllerResult<()> {
        self.controller.update_email_settings(&email).await?;
        self.state.write(|home| home.set_email(email));
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::ports::Controller;
    use crate::domain::action::{ActionPost, ActionPostResponse};
    use crate::domain::capability::{
        CapabilityResponse, CapabilityStateResponse, CapabilityTempData,
    };
    use crate::domain::device::{DeviceResponse, DeviceStateResponse};
    use crate::domain::email::EmailResponse;
    use crate::domain::livisi_response_type::LivisResponseType;
    use crate::domain::message::MessageRead;
    use crate::domain::relationship::RelationshipResponse;
    use crate::domain::unmount_service::USBStatus;
    use crate::domain::user::UserResponse;
    use crate::domain::user_storage::UserStorageResponse;
    use async_trait::async_trait;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Only `devices()`, `locations()` and `capability_states()` matter for the tests here; every
    /// other port method panics, which is the signal that a test reached
    /// further than intended.
    #[derive(Default)]
    struct CountingController {
        device_calls: AtomicUsize,
        location_calls: AtomicUsize,
    }

    #[async_trait]
    impl Controller for CountingController {
        async fn authenticate(&self) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn status(&self) -> ControllerResult<StatusResponse> {
            unimplemented!()
        }
        async fn users(&self) -> ControllerResult<UserResponse> {
            unimplemented!()
        }
        async fn devices(&self) -> ControllerResult<DeviceResponse> {
            self.device_calls.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::from_value(json!([{
                "manufacturer": "RWE",
                "type": "WDS",
                "version": "1.0",
                "product": "SHC.RWE",
                "serialNumber": "serial-2",
                "id": "device-2",
                "capabilities": ["/capability/cap-2"],
                "config": { "name": "New Window" }
            }]))
            .unwrap())
        }
        async fn device_states(&self) -> ControllerResult<DeviceStateResponse> {
            unimplemented!()
        }
        async fn hash(&self) -> ControllerResult<HashResponse> {
            unimplemented!()
        }
        async fn products(&self) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn install_product(&self, _product_type: String) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn relationships(&self) -> ControllerResult<Vec<RelationshipResponse>> {
            unimplemented!()
        }
        async fn local_tokens(&self) -> ControllerResult<Vec<LocalTokenResponse>> {
            unimplemented!()
        }
        async fn home_setup(&self) -> ControllerResult<HomeSetupResponse> {
            unimplemented!()
        }
        async fn update_home_setup(&self, _setup: &HomeSetupResponse) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn user_storage(&self) -> ControllerResult<UserStorageResponse> {
            unimplemented!()
        }
        async fn messages(&self) -> ControllerResult<Vec<MessageResponse>> {
            unimplemented!()
        }
        async fn message(&self, _id: String) -> ControllerResult<MessageResponse> {
            unimplemented!()
        }
        async fn delete_message(&self, _id: String) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn mark_message_read(&self, _id: String, _read: MessageRead) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn locations(&self) -> ControllerResult<Vec<LocationResponse>> {
            self.location_calls.fetch_add(1, Ordering::SeqCst);
            Ok(vec![])
        }
        async fn location(&self, _id: String) -> ControllerResult<LocationResponse> {
            unimplemented!()
        }
        async fn create_location(
            &self,
            _location: LocationResponse,
        ) -> ControllerResult<LocationResponse> {
            unimplemented!()
        }
        async fn update_location(
            &self,
            _id: String,
            _location: LocationResponse,
        ) -> ControllerResult<LocationResponse> {
            unimplemented!()
        }
        async fn delete_location(&self, _id: String) -> ControllerResult<LocationResponse> {
            unimplemented!()
        }
        async fn capabilities(&self) -> ControllerResult<CapabilityResponse> {
            Ok(serde_json::from_value(json!([{
                "id": "cap-2",
                "type": "WindowDoorSensor",
                "device": "/device/device-2",
                "config": { "name": "Contact", "activityLogActive": true }
            }]))
            .unwrap())
        }
        async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse> {
            Ok(serde_json::from_value(json!([{
                "id": "cap-2",
                "state": {
                    "isOpen": { "value": true, "lastChanged": "2026-12-20T10:00:00Z" }
                }
            }]))
            .unwrap())
        }
        async fn capability(&self, _id: String) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn configure_capability(
            &self,
            _id: String,
            _changes: Map<String, Value>,
        ) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn historic_data(
            &self,
            _path_and_query: &str,
        ) -> ControllerResult<Vec<CapabilityTempData>> {
            unimplemented!()
        }
        async fn interactions(&self) -> ControllerResult<Vec<InteractionResponse>> {
            unimplemented!()
        }
        async fn interaction(&self, _id: String) -> ControllerResult<InteractionResponse> {
            unimplemented!()
        }
        async fn update_interaction(&self, _id: String, _body: Value) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn create_interaction(&self, _body: Value) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn delete_interaction(&self, _id: String) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn update_device(&self, _id: String, _body: Value) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn create_device(&self, _body: Value) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn delete_device(&self, _id: String) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn trigger_interaction(&self, _id: String) -> ControllerResult<Value> {
            unimplemented!()
        }
        async fn post_action(
            &self,
            _action: ActionPost,
        ) -> ControllerResult<LivisResponseType<ActionPostResponse>> {
            unimplemented!()
        }
        async fn energy_history(&self, _: &EnergyQuery) -> ControllerResult<Vec<EnergyPoint>> {
            unimplemented!()
        }
        async fn images(&self, _: &str, _: u32, _: u32) -> ControllerResult<Vec<CameraImage>> {
            unimplemented!()
        }
        async fn image(&self, _: &str) -> ControllerResult<CameraImage> {
            unimplemented!()
        }
        async fn delete_image(&self, _: &str) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn email_settings(&self) -> ControllerResult<EmailAPI> {
            unimplemented!()
        }
        async fn update_email_settings(&self, _email: &EmailAPI) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn test_email(&self) -> ControllerResult<EmailResponse> {
            unimplemented!()
        }
        async fn unmount_usb_storage(&self) -> ControllerResult<()> {
            unimplemented!()
        }
        async fn usb_status(&self) -> ControllerResult<LivisResponseType<USBStatus>> {
            unimplemented!()
        }
    }

    #[tokio::test]
    async fn a_device_or_location_added_outside_the_gateway_is_picked_up_without_waiting_for_the_daily_refresh()
     {
        let controller = Arc::new(CountingController::default());
        let home = HomeService::new(controller.clone(), HomeState::new());

        assert_eq!(home.read(|home| home.devices.len()), 0);
        home.refresh_devices_and_locations().await;

        assert_eq!(
            controller.device_calls.load(Ordering::SeqCst),
            1,
            "devices() was not asked for the fresh list"
        );
        assert_eq!(
            controller.location_calls.load(Ordering::SeqCst),
            1,
            "locations() was not asked for the fresh list"
        );
        assert!(home.read(|home| home.devices.contains_key("device-2")));
    }

    /// Without its state a device has nothing to offer: `expose()` leaves it out.
    #[tokio::test]
    async fn a_device_picked_up_from_the_controller_comes_with_its_state() {
        let home = HomeService::new(Arc::new(CountingController::default()), HomeState::new());

        home.refresh_devices_and_locations().await;

        let states = home.read(|home| home.devices["device-2"].capability_state.clone());
        let states = states.expect("the new device has no state").0;
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].id, "cap-2");
        assert!(home.read(|home| {
            home.capabilities
                .iter()
                .any(|capability| capability.id == "cap-2")
        }));
    }
}
