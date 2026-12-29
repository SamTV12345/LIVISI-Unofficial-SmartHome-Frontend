//! The `Controller` for standalone mode: the gateway is the controller itself, so the home is
//! backed by the gateway's own store (the devices it paired over radio), not by an SHC.
//!
//! This is deliberately thin for now. It serves the paired devices as the device list; the
//! SHC-shaped extras (messages, interactions, products, e-mail, cameras, …) are empty, and the
//! actions an SHC would carry out — changing a device, sending a command — are reported as not
//! available until the radio command (TX) path is built. Device states arrive through the engine's
//! events into `HomeState`, not from here.

use async_trait::async_trait;
use livisi_home::application::{Controller, ControllerError, ControllerResult};
use livisi_home::domain::action::{ActionPost, ActionPostResponse};
use livisi_home::domain::capability::{
    CapabilityResponse, CapabilityStateResponse, CapabilityTempData,
};
use livisi_home::domain::device::{DevicePost, DeviceResponse, DeviceStateResponse};
use livisi_home::domain::email::{EmailAPI, EmailResponse};
use livisi_home::domain::energy::{EnergyPoint, EnergyQuery};
use livisi_home::domain::hash::HashResponse;
use livisi_home::domain::home_setup::HomeSetupResponse;
use livisi_home::domain::image::CameraImage;
use livisi_home::domain::interaction::InteractionResponse;
use livisi_home::domain::livisi_response_type::LivisResponseType;
use livisi_home::domain::local_token::LocalTokenResponse;
use livisi_home::domain::location::LocationResponse;
use livisi_home::domain::message::{MessageRead, MessageResponse};
use livisi_home::domain::relationship::RelationshipResponse;
use livisi_home::domain::status::StatusResponse;
use livisi_home::domain::unmount_service::USBStatus;
use livisi_home::domain::user::UserResponse;
use livisi_home::domain::user_storage::UserStorageResponse;
use serde_json::{Map, Value};
use std::sync::Arc;

use crate::shc_store::ShcStore;

/// Backs the home with the gateway's own paired devices instead of an SHC.
pub(crate) struct StandaloneController {
    store: Arc<dyn ShcStore>,
}

impl StandaloneController {
    pub(crate) fn new(store: Arc<dyn ShcStore>) -> Self {
        Self { store }
    }
}

/// The reason given for everything the gateway cannot (yet) do on its own.
fn unsupported(what: &str) -> ControllerError {
    format!("{what} is not available in standalone mode yet").into()
}

#[async_trait]
impl Controller for StandaloneController {
    async fn authenticate(&self) -> ControllerResult<()> {
        Ok(())
    }

    async fn status(&self) -> ControllerResult<StatusResponse> {
        Ok(StatusResponse::default())
    }

    async fn users(&self) -> ControllerResult<UserResponse> {
        Ok(UserResponse::default())
    }

    async fn devices(&self) -> ControllerResult<DeviceResponse> {
        let paired = self
            .store
            .paired_devices()
            .await
            .map_err(ControllerError::from)?;
        let devices = paired
            .into_iter()
            .map(|(address, pairing)| DevicePost {
                manufacturer: "RWE".to_string(),
                r#type: "RadioDevice".to_string(),
                serial_number: pairing.sgtin.clone(),
                id: Some(address),
                ..Default::default()
            })
            .collect();
        Ok(DeviceResponse(devices))
    }

    async fn device_states(&self) -> ControllerResult<DeviceStateResponse> {
        Ok(DeviceStateResponse::default())
    }

    async fn hash(&self) -> ControllerResult<HashResponse> {
        Ok(HashResponse::default())
    }

    async fn products(&self) -> ControllerResult<Value> {
        Ok(Value::Array(Vec::new()))
    }

    async fn install_product(&self, _product_type: String) -> ControllerResult<Value> {
        Err(unsupported("Installing a product"))
    }

    async fn relationships(&self) -> ControllerResult<Vec<RelationshipResponse>> {
        Ok(Vec::new())
    }

    async fn local_tokens(&self) -> ControllerResult<Vec<LocalTokenResponse>> {
        Ok(Vec::new())
    }

    async fn home_setup(&self) -> ControllerResult<HomeSetupResponse> {
        Ok(HomeSetupResponse::default())
    }

    async fn update_home_setup(&self, _setup: &HomeSetupResponse) -> ControllerResult<()> {
        Err(unsupported("Changing the home setup"))
    }

    async fn user_storage(&self) -> ControllerResult<UserStorageResponse> {
        Ok(UserStorageResponse(Vec::new()))
    }

    async fn messages(&self) -> ControllerResult<Vec<MessageResponse>> {
        Ok(Vec::new())
    }

    async fn message(&self, _id: String) -> ControllerResult<MessageResponse> {
        Err(unsupported("Messages"))
    }

    async fn delete_message(&self, _id: String) -> ControllerResult<()> {
        Err(unsupported("Messages"))
    }

    async fn mark_message_read(&self, _id: String, _read: MessageRead) -> ControllerResult<()> {
        Err(unsupported("Messages"))
    }

    async fn locations(&self) -> ControllerResult<Vec<LocationResponse>> {
        Ok(Vec::new())
    }

    async fn location(&self, _id: String) -> ControllerResult<LocationResponse> {
        Err(unsupported("Locations"))
    }

    async fn create_location(
        &self,
        _location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        Err(unsupported("Creating a location"))
    }

    async fn update_location(
        &self,
        _id: String,
        _location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        Err(unsupported("Changing a location"))
    }

    async fn delete_location(&self, _id: String) -> ControllerResult<LocationResponse> {
        Err(unsupported("Deleting a location"))
    }

    async fn capabilities(&self) -> ControllerResult<CapabilityResponse> {
        Ok(CapabilityResponse::default())
    }

    async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse> {
        Ok(CapabilityStateResponse::default())
    }

    async fn capability(&self, _id: String) -> ControllerResult<Value> {
        Err(unsupported("Capabilities"))
    }

    async fn configure_capability(
        &self,
        _id: String,
        _changes: Map<String, Value>,
    ) -> ControllerResult<()> {
        Err(unsupported("Configuring a capability"))
    }

    async fn historic_data(
        &self,
        _path_and_query: &str,
    ) -> ControllerResult<Vec<CapabilityTempData>> {
        Ok(Vec::new())
    }

    async fn interactions(&self) -> ControllerResult<Vec<InteractionResponse>> {
        Ok(Vec::new())
    }

    async fn interaction(&self, _id: String) -> ControllerResult<InteractionResponse> {
        Err(unsupported("Interactions"))
    }

    async fn update_interaction(&self, _id: String, _body: Value) -> ControllerResult<Value> {
        Err(unsupported("Interactions"))
    }

    async fn create_interaction(&self, _body: Value) -> ControllerResult<Value> {
        Err(unsupported("Interactions"))
    }

    async fn delete_interaction(&self, _id: String) -> ControllerResult<Value> {
        Err(unsupported("Interactions"))
    }

    async fn update_device(&self, _id: String, _body: Value) -> ControllerResult<Value> {
        Err(unsupported("Changing a device"))
    }

    async fn create_device(&self, _body: Value) -> ControllerResult<Value> {
        Err(unsupported("Adding a device"))
    }

    async fn delete_device(&self, _id: String) -> ControllerResult<Value> {
        Err(unsupported("Deleting a device"))
    }

    async fn trigger_interaction(&self, _id: String) -> ControllerResult<Value> {
        Err(unsupported("Interactions"))
    }

    async fn post_action(
        &self,
        _action: ActionPost,
    ) -> ControllerResult<LivisResponseType<ActionPostResponse>> {
        Err(unsupported("Sending a command to a device"))
    }

    async fn energy_history(&self, _query: &EnergyQuery) -> ControllerResult<Vec<EnergyPoint>> {
        Ok(Vec::new())
    }

    async fn images(
        &self,
        _camera: &str,
        _page: u32,
        _page_size: u32,
    ) -> ControllerResult<Vec<CameraImage>> {
        Ok(Vec::new())
    }

    async fn image(&self, _id: &str) -> ControllerResult<CameraImage> {
        Err(unsupported("Camera images"))
    }

    async fn delete_image(&self, _id: &str) -> ControllerResult<()> {
        Err(unsupported("Camera images"))
    }

    async fn email_settings(&self) -> ControllerResult<EmailAPI> {
        Ok(EmailAPI::default())
    }

    async fn update_email_settings(&self, _email: &EmailAPI) -> ControllerResult<()> {
        Err(unsupported("E-mail settings"))
    }

    async fn test_email(&self) -> ControllerResult<EmailResponse> {
        Err(unsupported("E-mail settings"))
    }

    async fn unmount_usb_storage(&self) -> ControllerResult<()> {
        Err(unsupported("USB storage"))
    }

    async fn usb_status(&self) -> ControllerResult<LivisResponseType<USBStatus>> {
        Ok(LivisResponseType::Ok(USBStatus {
            external_storage: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shc_store::Pairing;

    struct FakeStore(Vec<(String, Pairing)>);

    #[async_trait]
    impl ShcStore for FakeStore {
        async fn network_key(&self, fresh: &[u8; 16]) -> Result<[u8; 16], String> {
            Ok(*fresh)
        }
        async fn device_key(&self, _sgtin: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        async fn device_keys(&self) -> Result<Vec<(String, String)>, String> {
            Ok(Vec::new())
        }
        async fn remember_pairing(
            &self,
            _address: &str,
            _sgtin: &str,
            _security_sequence: [u8; 4],
        ) -> Result<(), String> {
            Ok(())
        }
        async fn pairing(&self, _address: &str) -> Result<Option<Pairing>, String> {
            Ok(None)
        }
        async fn paired_devices(&self) -> Result<Vec<(String, Pairing)>, String> {
            Ok(self.0.clone())
        }
    }

    fn pairing(sgtin: &str) -> Pairing {
        Pairing {
            sgtin: sgtin.to_string(),
            security_sequence: [0, 0, 0, 1],
        }
    }

    #[tokio::test]
    async fn devices_come_from_the_paired_devices_in_the_store() {
        let store = Arc::new(FakeStore(vec![
            ("3311cf".to_string(), pairing("3014f7489c59450000008ea6")),
            ("2dcf14".to_string(), pairing("3014f7489c59450000008eb0")),
        ]));
        let controller = StandaloneController::new(store);

        let DeviceResponse(devices) = controller.devices().await.expect("devices");
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].id.as_deref(), Some("3311cf"));
        assert_eq!(devices[0].serial_number, "3014f7489c59450000008ea6");
        assert_eq!(devices[1].id.as_deref(), Some("2dcf14"));
    }

    #[tokio::test]
    async fn commands_are_reported_unsupported_until_the_radio_tx_path_exists() {
        let controller = StandaloneController::new(Arc::new(FakeStore(Vec::new())));
        assert!(
            controller
                .post_action(livisi_home::domain::action::ActionPost::default())
                .await
                .is_err()
        );
    }
}
