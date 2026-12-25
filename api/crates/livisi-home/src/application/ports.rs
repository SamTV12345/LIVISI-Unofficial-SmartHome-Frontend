//! What the home needs from the outside world. Adapters implement these.

use async_trait::async_trait;
use serde_json::{Map, Value};

use crate::domain::HomeEvent;
use crate::domain::action::{ActionPost, ActionPostResponse};
use crate::domain::capability::{CapabilityResponse, CapabilityStateResponse, CapabilityTempData};
use crate::domain::device::{DeviceResponse, DeviceStateResponse};
use crate::domain::email::{EmailAPI, EmailResponse};
use crate::domain::hash::HashResponse;
use crate::domain::home_setup::HomeSetupResponse;
use crate::domain::interaction::InteractionResponse;
use crate::domain::livisi_response_type::LivisResponseType;
use crate::domain::local_token::LocalTokenResponse;
use crate::domain::location::LocationResponse;
use crate::domain::message::{MessageRead, MessageResponse};
use crate::domain::relationship::RelationshipResponse;
use crate::domain::status::StatusResponse;
use crate::domain::unmount_service::USBStatus;
use crate::domain::user::UserResponse;
use crate::domain::user_storage::UserStorageResponse;

/// The controller could not be reached, or did not answer in a usable way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControllerError(pub String);

impl std::fmt::Display for ControllerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ControllerError {}

impl From<String> for ControllerError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

pub type ControllerResult<T> = Result<T, ControllerError>;

/// The LIVISI Smart Home Controller, as the home sees it.
#[async_trait]
pub trait Controller: Send + Sync {
    /// Logs in (again). Everything else needs it to have worked.
    async fn authenticate(&self) -> ControllerResult<()>;

    async fn status(&self) -> ControllerResult<StatusResponse>;
    async fn users(&self) -> ControllerResult<UserResponse>;
    async fn devices(&self) -> ControllerResult<DeviceResponse>;
    async fn device_states(&self) -> ControllerResult<DeviceStateResponse>;
    async fn hash(&self) -> ControllerResult<HashResponse>;
    async fn products(&self) -> ControllerResult<Value>;
    /// Installs the driver of a product on the controller.
    async fn install_product(&self, product_type: String) -> ControllerResult<Value>;
    async fn relationships(&self) -> ControllerResult<Vec<RelationshipResponse>>;
    async fn local_tokens(&self) -> ControllerResult<Vec<LocalTokenResponse>>;
    async fn home_setup(&self) -> ControllerResult<HomeSetupResponse>;

    async fn update_home_setup(&self, setup: &HomeSetupResponse) -> ControllerResult<u16>;
    async fn user_storage(&self) -> ControllerResult<UserStorageResponse>;

    async fn messages(&self) -> ControllerResult<Vec<MessageResponse>>;
    async fn message(&self, id: String) -> ControllerResult<MessageResponse>;
    /// Whether the controller accepted the deletion.
    async fn delete_message(&self, id: String) -> ControllerResult<bool>;
    /// Whether the controller accepted the change.
    async fn mark_message_read(&self, id: String, read: MessageRead) -> ControllerResult<bool>;

    async fn locations(&self) -> ControllerResult<Vec<LocationResponse>>;
    async fn location(&self, id: String) -> ControllerResult<LocationResponse>;
    async fn create_location(
        &self,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse>;
    async fn update_location(
        &self,
        id: String,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse>;
    async fn delete_location(&self, id: String) -> ControllerResult<LocationResponse>;

    async fn capabilities(&self) -> ControllerResult<CapabilityResponse>;
    async fn capability_states(&self) -> ControllerResult<CapabilityStateResponse>;
    /// One capability with everything the controller stores about it.
    async fn capability(&self, id: String) -> ControllerResult<Value>;
    /// Changes the given settings of a capability and leaves its others alone.
    async fn configure_capability(
        &self,
        id: String,
        changes: Map<String, Value>,
    ) -> ControllerResult<()>;
    /// `path_and_query` is the controller's own `/data/capability/...` address.
    async fn historic_data(
        &self,
        path_and_query: &str,
    ) -> ControllerResult<Vec<CapabilityTempData>>;

    async fn interactions(&self) -> ControllerResult<Vec<InteractionResponse>>;
    async fn interaction(&self, id: String) -> ControllerResult<InteractionResponse>;
    async fn update_interaction(&self, id: String, body: Value) -> ControllerResult<Value>;
    async fn create_interaction(&self, body: Value) -> ControllerResult<Value>;
    async fn delete_interaction(&self, id: String) -> ControllerResult<Value>;

    /// Stores the settings of a device (name, room, tags) the controller found or already has.
    async fn update_device(&self, id: String, body: Value) -> ControllerResult<Value>;
    /// Adds a device the controller found while searching; it does not know it yet, so `PUT` would not do.
    async fn create_device(&self, body: Value) -> ControllerResult<Value>;
    async fn delete_device(&self, id: String) -> ControllerResult<Value>;
    async fn trigger_interaction(&self, id: String) -> ControllerResult<Value>;

    async fn post_action(
        &self,
        action: ActionPost,
    ) -> ControllerResult<LivisResponseType<ActionPostResponse>>;

    async fn email_settings(&self) -> ControllerResult<EmailAPI>;
    /// The HTTP status the controller answered with.
    async fn update_email_settings(&self, email: &EmailAPI) -> ControllerResult<u16>;
    async fn test_email(&self) -> ControllerResult<EmailResponse>;

    async fn unmount_usb_storage(&self) -> ControllerResult<()>;
    async fn usb_status(&self) -> ControllerResult<LivisResponseType<USBStatus>>;
}

/// Where the home says what happened.
#[async_trait]
pub trait HomeEvents: Send + Sync {
    async fn publish(&self, event: &HomeEvent) -> Result<(), String>;
}
