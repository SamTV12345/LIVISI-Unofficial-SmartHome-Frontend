use async_trait::async_trait;
use livisi_home::application::{Controller, ControllerError, ControllerResult};
use livisi_home::domain::action::{ActionPost, ActionPostResponse};
use livisi_home::domain::capability::{
    CapabilityResponse, CapabilityStateResponse, CapabilityTempData,
};
use livisi_home::domain::device::{DeviceResponse, DeviceStateResponse};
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

use crate::{ShcApi, ShcClient};

/// The SHC behind the home's [`Controller`] port.
#[derive(Clone)]
pub struct ShcController {
    client: ShcClient,
    api: ShcApi,
}

impl ShcController {
    pub fn new(client: ShcClient) -> Self {
        let api = ShcApi::new(&client);
        Self { client, api }
    }

    pub fn client(&self) -> &ShcClient {
        &self.client
    }
}

fn failed(error: impl Into<ControllerError>) -> ControllerError {
    error.into()
}

#[async_trait]
impl Controller for ShcController {
    async fn authenticate(&self) -> ControllerResult<()> {
        self.client.authenticate().await.map_err(failed)
    }

    async fn status(&self) -> ControllerResult<StatusResponse> {
        self.api.status.get_status().await.map_err(failed)
    }

    async fn users(&self) -> ControllerResult<UserResponse> {
        self.api.users.get_users().await.map_err(failed)
    }

    async fn devices(&self) -> ControllerResult<DeviceResponse> {
        self.api.devices.get_devices().await.map_err(failed)
    }

    async fn device_states(&self) -> ControllerResult<DeviceStateResponse> {
        self.api
            .devices
            .get_all_device_states()
            .await
            .map_err(failed)
    }

    async fn hash(&self) -> ControllerResult<HashResponse> {
        self.api.hash.get_hash().await.map_err(failed)
    }

    async fn install_product(&self, product_type: String) -> ControllerResult<Value> {
        self.api
            .product
            .install_product(&product_type)
            .await
            .map_err(failed)
    }

    async fn products(&self) -> ControllerResult<Value> {
        self.api.product.get_products().await.map_err(failed)
    }

    async fn relationships(&self) -> ControllerResult<Vec<RelationshipResponse>> {
        self.api
            .relationship
            .get_relationship()
            .await
            .map_err(failed)
    }

    async fn local_tokens(&self) -> ControllerResult<Vec<LocalTokenResponse>> {
        self.api
            .local_tokens
            .get_local_tokens()
            .await
            .map_err(failed)
    }

    async fn home_setup(&self) -> ControllerResult<HomeSetupResponse> {
        self.api.home.get_home_setup().await.map_err(failed)
    }

    async fn update_home_setup(&self, setup: &HomeSetupResponse) -> ControllerResult<()> {
        self.api.home.update_home_setup(setup).await.map_err(failed)
    }

    async fn user_storage(&self) -> ControllerResult<UserStorageResponse> {
        self.api
            .user_storage
            .get_user_storage()
            .await
            .map_err(failed)
    }

    async fn messages(&self) -> ControllerResult<Vec<MessageResponse>> {
        self.api.messages.get_messages().await.map_err(failed)
    }

    async fn message(&self, id: String) -> ControllerResult<MessageResponse> {
        self.api
            .messages
            .get_message_by_id(id)
            .await
            .map_err(failed)
    }

    async fn delete_message(&self, id: String) -> ControllerResult<()> {
        self.api
            .messages
            .delete_message_by_id(id)
            .await
            .map_err(failed)
    }

    async fn mark_message_read(&self, id: String, read: MessageRead) -> ControllerResult<()> {
        self.api
            .messages
            .update_mesage_read(id, read)
            .await
            .map_err(failed)
    }

    async fn locations(&self) -> ControllerResult<Vec<LocationResponse>> {
        self.api.locations.get_locations().await.map_err(failed)
    }

    async fn location(&self, id: String) -> ControllerResult<LocationResponse> {
        self.api
            .locations
            .get_location_by_id(id)
            .await
            .map_err(failed)
    }

    async fn create_location(
        &self,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.api
            .locations
            .create_location(location)
            .await
            .map_err(failed)
    }

    async fn update_location(
        &self,
        id: String,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.api
            .locations
            .update_location(location, id)
            .await
            .map_err(failed)
    }

    async fn delete_location(&self, id: String) -> ControllerResult<LocationResponse> {
        self.api.locations.delete_location(id).await.map_err(failed)
    }

    async fn capabilities(&self) -> ControllerResult<CapabilityResponse> {
        self.api
            .capabilities
            .get_capabilities()
            .await
            .map_err(failed)
    }

    async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse> {
        self.api
            .capabilities
            .get_all_capability_states()
            .await
            .map_err(failed)
    }

    async fn historic_data(
        &self,
        path_and_query: &str,
    ) -> ControllerResult<Vec<CapabilityTempData>> {
        self.api
            .capabilities
            .get_historic_data(path_and_query)
            .await
            .map_err(failed)
    }

    async fn capability(&self, id: String) -> ControllerResult<Value> {
        self.api
            .capabilities
            .get_capability(&id)
            .await
            .map_err(failed)
    }

    async fn configure_capability(
        &self,
        id: String,
        changes: Map<String, Value>,
    ) -> ControllerResult<()> {
        self.api
            .capabilities
            .configure(&id, &changes)
            .await
            .map_err(failed)
    }

    async fn interactions(&self) -> ControllerResult<Vec<InteractionResponse>> {
        self.api.interaction.get_interaction().await.map_err(failed)
    }

    async fn interaction(&self, id: String) -> ControllerResult<InteractionResponse> {
        self.api
            .interaction
            .get_interaction_by_id(id)
            .await
            .map_err(failed)
    }

    async fn update_interaction(&self, id: String, body: Value) -> ControllerResult<Value> {
        self.api
            .interaction
            .update_interaction_by_id(id, body)
            .await
            .map_err(failed)
    }

    async fn create_interaction(&self, body: Value) -> ControllerResult<Value> {
        self.api
            .interaction
            .create_interaction(body)
            .await
            .map_err(failed)
    }

    async fn delete_interaction(&self, id: String) -> ControllerResult<Value> {
        self.api
            .interaction
            .delete_interaction(id)
            .await
            .map_err(failed)
    }

    async fn update_device(&self, id: String, body: Value) -> ControllerResult<Value> {
        self.api
            .devices
            .update_device(id, body)
            .await
            .map_err(failed)
    }

    async fn create_device(&self, body: Value) -> ControllerResult<Value> {
        self.api.devices.create_device(body).await.map_err(failed)
    }

    async fn delete_device(&self, id: String) -> ControllerResult<Value> {
        self.api.devices.delete_device(id).await.map_err(failed)
    }

    async fn trigger_interaction(&self, id: String) -> ControllerResult<Value> {
        self.api
            .interaction
            .trigger_interaction(id)
            .await
            .map_err(failed)
    }

    async fn post_action(
        &self,
        action: ActionPost,
    ) -> ControllerResult<LivisResponseType<ActionPostResponse>> {
        self.api.action.post_action(action).await.map_err(failed)
    }

    async fn energy_history(&self, query: &EnergyQuery) -> ControllerResult<Vec<EnergyPoint>> {
        self.api.energy.history(query).await.map_err(failed)
    }

    async fn images(
        &self,
        camera: &str,
        page: u32,
        page_size: u32,
    ) -> ControllerResult<Vec<CameraImage>> {
        self.api
            .images
            .list(camera, page, page_size)
            .await
            .map_err(failed)
    }

    async fn image(&self, id: &str) -> ControllerResult<CameraImage> {
        self.api.images.get(id).await.map_err(failed)
    }

    async fn delete_image(&self, id: &str) -> ControllerResult<()> {
        self.api.images.delete(id).await.map_err(failed)
    }

    async fn email_settings(&self) -> ControllerResult<EmailAPI> {
        self.api.email.get_email_settings().await.map_err(failed)
    }

    async fn update_email_settings(&self, email: &EmailAPI) -> ControllerResult<()> {
        self.api
            .email
            .update_email_settings(email)
            .await
            .map_err(failed)
    }

    async fn test_email(&self) -> ControllerResult<EmailResponse> {
        self.api.email.test_email().await.map_err(failed)
    }

    async fn unmount_usb_storage(&self) -> ControllerResult<()> {
        self.api
            .usb_service
            .unmount_usb_storage()
            .await
            .map_err(failed)
    }

    async fn usb_status(&self) -> ControllerResult<LivisResponseType<USBStatus>> {
        self.api.usb_service.get_usb_status().await.map_err(failed)
    }
}
