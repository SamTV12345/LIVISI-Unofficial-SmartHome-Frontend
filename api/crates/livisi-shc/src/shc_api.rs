use crate::api_lib::action::Action;
use crate::api_lib::capability::Capability;
use crate::api_lib::device::Device;
use crate::api_lib::email::Email;
use crate::api_lib::energy::Energy;
use crate::api_lib::hash::Hash;
use crate::api_lib::home::Home;
use crate::api_lib::image::Image;
use crate::api_lib::interaction::Interaction;
use crate::api_lib::local_token::LocalToken;
use crate::api_lib::location::Location;
use crate::api_lib::message::Message;
use crate::api_lib::product::Product;
use crate::api_lib::relationship::Relationship;
use crate::api_lib::status::Status;
use crate::api_lib::unmount_service::USBService;
use crate::api_lib::user::User;
use crate::api_lib::user_storage::UserStorage;
use crate::client::ShcClient;

/// All REST resources of the SHC, sharing one [`ShcClient`].
#[derive(Clone)]
pub struct ShcApi {
    pub status: Status,
    pub users: User,
    pub devices: Device,
    pub hash: Hash,
    pub product: Product,
    pub messages: Message,
    pub locations: Location,
    pub capabilities: Capability,
    pub home: Home,
    pub action: Action,
    pub relationship: Relationship,
    pub interaction: Interaction,
    pub usb_service: USBService,
    pub email: Email,
    pub energy: Energy,
    pub images: Image,
    pub user_storage: UserStorage,
    pub local_tokens: LocalToken,
}

impl ShcApi {
    pub fn new(client: &ShcClient) -> Self {
        Self {
            status: Status::new(client),
            users: User::new(client),
            devices: Device::new(client),
            hash: Hash::new(client),
            product: Product::new(client),
            messages: Message::new(client),
            locations: Location::new(client),
            capabilities: Capability::new(client),
            home: Home::new(client),
            action: Action::new(client),
            relationship: Relationship::new(client),
            interaction: Interaction::new(client),
            usb_service: USBService::new(client),
            email: Email::new(client),
            energy: Energy::new(client),
            images: Image::new(client),
            user_storage: UserStorage::new(client),
            local_tokens: LocalToken::new(client),
        }
    }
}
