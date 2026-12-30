//! The `Controller` for standalone mode: the gateway is the controller itself, so the home is
//! backed by the gateway's own store (the devices it paired over radio), not by an SHC.
//!
//! This is deliberately thin for now. It serves the paired devices as the device list (with the
//! gateway itself at the front as the controller the UI looks for); the SHC-shaped extras
//! (messages, interactions, products, e-mail, cameras, …) are empty. A device search, which the UI
//! sends as an SHC action, is turned into the radio engine's pairing so the same flow works here;
//! the other actions an SHC would carry out, like sending a command, are reported as not available until the radio command (TX) path is built. Device states arrive through the
//! engine's events into `HomeState`, not from here.

use async_trait::async_trait;
use livisi_home::application::{Controller, ControllerError, ControllerResult};
use livisi_home::domain::action::{ActionPost, ActionPostResponse};
use livisi_home::domain::capability::{
    CapabilityResponse, CapabilityStateResponse, CapabilityTempData,
};
use livisi_home::domain::device::{DeviceConfig, DevicePost, DeviceResponse, DeviceStateResponse};
use livisi_home::domain::email::{EmailAPI, EmailResponse};
use livisi_home::domain::energy::{EnergyPoint, EnergyQuery};
use livisi_home::domain::hash::HashResponse;
use livisi_home::domain::home_setup::{HomeSetupConfig, HomeSetupResponse};
use livisi_home::domain::image::CameraImage;
use livisi_home::domain::interaction::InteractionResponse;
use livisi_home::domain::livisi_response_type::LivisResponseType;
use livisi_home::domain::local_token::LocalTokenResponse;
use livisi_home::domain::location::{LocationConfig, LocationResponse};
use livisi_home::domain::message::{MessageRead, MessageResponse};
use livisi_home::domain::relationship::RelationshipResponse;
use livisi_home::domain::status::StatusResponse;
use livisi_home::domain::unmount_service::USBStatus;
use livisi_home::domain::user::UserResponse;
use livisi_home::domain::user_storage::UserStorageResponse;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::shc_protocol::DeviceProtocol;
use crate::shc_store::{DeviceMeta, ShcStore, StoredLocation};

/// Backs the home with the gateway's own paired devices instead of an SHC.
pub(crate) struct StandaloneController {
    store: Arc<dyn ShcStore>,
    /// The radio engine, when SHC mode is on. It is what turns pairing on and off, so the
    /// controller can carry out a device search over radio instead of over an SHC. `None` in the
    /// open-source build, which has no engine; a search then reports that it cannot pair.
    protocol: Option<Arc<dyn DeviceProtocol>>,
}

impl StandaloneController {
    pub(crate) fn new(store: Arc<dyn ShcStore>, protocol: Option<Arc<dyn DeviceProtocol>>) -> Self {
        Self { store, protocol }
    }

    /// Records the name, the room, the category and the picture out of a device body of the UI.
    async fn keep_details(&self, address: &str, body: &Value) -> ControllerResult<Value> {
        let (name, location) = name_and_location(body);
        self.store
            .set_device_meta(address, name, location)
            .await
            .map_err(ControllerError::local)?;
        if let Some(tags) = body.get("tags").filter(|tags| tags.is_object()) {
            self.store
                .set_device_tags(address, &tags.to_string())
                .await
                .map_err(ControllerError::local)?;
        }
        Ok(serde_json::json!({ "id": address }))
    }
}

/// The reason given for everything the gateway cannot (yet) do on its own.
fn unsupported(what: &str) -> ControllerError {
    ControllerError::unsupported(format!("{what} is not available in standalone mode yet"))
}

/// The id of the gateway's own controller device. A radio device address is three bytes (six hex
/// characters), so this longer, non-hex id cannot collide with one.
const SELF_CONTROLLER_ID: &str = "standalone-controller";

/// The gateway presenting *itself* as the SHC/"Zentrale": a device of type `SHCA`, the shape the
/// web UI looks for with `findController`. In proxy mode the real SHC returns such a device in its
/// own list; standalone mode has to supply it, or the UI finds no controller and the controller,
/// WLAN, factory-reset and add-device pages have no central to work with.
fn self_controller_device() -> DevicePost {
    DevicePost {
        manufacturer: "RWE".to_string(),
        r#type: "SHCA".to_string(),
        product: "core.RWE".to_string(),
        id: Some(SELF_CONTROLLER_ID.to_string()),
        config: Some(DeviceConfig {
            name: Some("SmartHome Controller".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// The name and room from a device body the UI sends when adding or changing a device:
/// `config.name` and `location`. Either may be absent.
fn name_and_location(body: &Value) -> (Option<&str>, Option<&str>) {
    let name = body
        .get("config")
        .and_then(|config| config.get("name"))
        .and_then(Value::as_str);
    let location = body.get("location").and_then(Value::as_str);
    (name, location)
}

/// A stored room as the API shape the UI expects.
fn to_location(stored: StoredLocation) -> LocationResponse {
    LocationResponse {
        config: LocationConfig {
            name: stored.name,
            r#type: stored.kind,
        },
        id: stored.id,
        tags: None,
        devices: None,
    }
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
            .map_err(ControllerError::local)?;
        let mut meta: HashMap<String, DeviceMeta> = self
            .store
            .device_meta()
            .await
            .map_err(ControllerError::local)?
            .into_iter()
            .collect();
        // The gateway itself comes first, as the controller the UI looks for, then the devices it
        // has paired over radio, each carrying the name and room the user gave it (if any).
        let mut devices = vec![self_controller_device()];
        devices.extend(paired.into_iter().map(|(address, pairing)| {
            let named = meta.remove(&address).unwrap_or_default();
            DevicePost {
                manufacturer: "RWE".to_string(),
                // The device's own type (e.g. "PSS"), so the UI lists it typed like the original
                // app. Until a device announces its type, it falls back to a bare radio device.
                r#type: named
                    .device_type
                    .filter(|kind| !kind.is_empty())
                    .unwrap_or_else(|| "RadioDevice".to_string()),
                serial_number: pairing.sgtin.clone(),
                location: named.location,
                tags: named.tags.and_then(|tags| serde_json::from_str(&tags).ok()),
                config: named.name.map(|name| DeviceConfig {
                    name: Some(name),
                    ..Default::default()
                }),
                id: Some(address),
                ..Default::default()
            }
        }));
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
        let stored = self
            .store
            .home_setup()
            .await
            .map_err(ControllerError::local)?;
        match stored {
            Some(setup) => serde_json::from_str(&setup)
                .map_err(|err| ControllerError::local(format!("Unreadable home setup: {err}"))),
            // The UI only saves a home that has a name.
            None => Ok(HomeSetupResponse {
                config: HomeSetupConfig {
                    name: "SmartHome".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            }),
        }
    }

    async fn update_home_setup(&self, setup: &HomeSetupResponse) -> ControllerResult<()> {
        let setup =
            serde_json::to_string(setup).map_err(|err| ControllerError::local(err.to_string()))?;
        self.store
            .save_home_setup(&setup)
            .await
            .map_err(ControllerError::local)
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
        let stored = self
            .store
            .locations()
            .await
            .map_err(ControllerError::local)?;
        Ok(stored.into_iter().map(to_location).collect())
    }

    async fn location(&self, id: String) -> ControllerResult<LocationResponse> {
        let stored = self
            .store
            .locations()
            .await
            .map_err(ControllerError::local)?;
        stored
            .into_iter()
            .find(|room| room.id == id)
            .map(to_location)
            .ok_or_else(|| ControllerError::local("No such room"))
    }

    async fn create_location(
        &self,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.store
            .save_location(&location.id, &location.config.name, &location.config.r#type)
            .await
            .map_err(ControllerError::local)?;
        Ok(location)
    }

    async fn update_location(
        &self,
        id: String,
        location: LocationResponse,
    ) -> ControllerResult<LocationResponse> {
        self.store
            .save_location(&id, &location.config.name, &location.config.r#type)
            .await
            .map_err(ControllerError::local)?;
        Ok(LocationResponse { id, ..location })
    }

    async fn delete_location(&self, id: String) -> ControllerResult<LocationResponse> {
        let stored = self
            .store
            .locations()
            .await
            .map_err(ControllerError::local)?;
        let removed = stored
            .into_iter()
            .find(|room| room.id == id)
            .map(to_location)
            .ok_or_else(|| ControllerError::local("No such room"))?;
        self.store
            .remove_location(&id)
            .await
            .map_err(ControllerError::local)?;
        Ok(removed)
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

    async fn update_device(&self, id: String, body: Value) -> ControllerResult<Value> {
        if id == SELF_CONTROLLER_ID {
            return Err(unsupported("Changing the controller"));
        }
        self.keep_details(&id, &body).await
    }

    async fn create_device(&self, body: Value) -> ControllerResult<Value> {
        // The device was already paired over radio; adding it only records what the user gave it.
        // The body is the found device sent back, so its id is the radio address.
        let address = body
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| ControllerError::local("A device to add needs an id"))?;
        self.keep_details(address, &body).await
    }

    async fn delete_device(&self, id: String) -> ControllerResult<Value> {
        if id == SELF_CONTROLLER_ID {
            return Err(unsupported("Removing the controller"));
        }
        // The device is not told, as there is no way to send yet: it keeps the network key until
        // it is reset by hand, and only then can it be paired again.
        let known = self
            .store
            .forget_device(&id)
            .await
            .map_err(ControllerError::local)?;
        if known {
            Ok(serde_json::json!({ "id": id }))
        } else {
            Err(ControllerError::local("No such device"))
        }
    }

    async fn trigger_interaction(&self, _id: String) -> ControllerResult<Value> {
        Err(unsupported("Interactions"))
    }

    async fn post_action(
        &self,
        action: ActionPost,
    ) -> ControllerResult<LivisResponseType<ActionPostResponse>> {
        // In the web UI a device search is an action on the SHC. Standalone has no SHC, so the same
        // action has to drive the radio engine's pairing instead — the UI stays unchanged and the
        // "add device" flow works whichever mode the gateway runs in.
        let on = match action.r#type.as_str() {
            "ActivateDeviceDiscovery" => true,
            "DeactivateDeviceDiscovery" => false,
            _ => return Err(unsupported("Sending a command to a device")),
        };
        let Some(protocol) = &self.protocol else {
            return Err(ControllerError::unsupported(
                "Pairing needs the radio engine, which this build does not have",
            ));
        };
        if protocol.set_pairing(on).await {
            Ok(LivisResponseType::Ok(ActionPostResponse {
                r#type: action.r#type,
                result_code: "Success".to_string(),
                ..Default::default()
            }))
        } else {
            Err(ControllerError::local("The gateway cannot pair right now"))
        }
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
    use crate::shc_protocol::{PacketMeta, PacketOutcome};
    use crate::shc_store::Pairing;
    use livisi_home::domain::action::ActionPost;
    use std::sync::Mutex;

    struct FakeStore {
        pairings: Vec<(String, Pairing)>,
        meta: Mutex<HashMap<String, DeviceMeta>>,
        locations: Mutex<Vec<StoredLocation>>,
    }

    /// A store holding the given pairings and no device metadata or rooms yet.
    fn store(pairings: Vec<(String, Pairing)>) -> Arc<FakeStore> {
        Arc::new(FakeStore {
            pairings,
            meta: Mutex::new(HashMap::new()),
            locations: Mutex::new(Vec::new()),
        })
    }

    /// A stand-in engine that records the pairing switches asked of it and answers each with a
    /// fixed result, so the controller's routing of a search can be checked without real radio.
    struct FakeProtocol {
        switches: Mutex<Vec<bool>>,
        answer: bool,
    }

    impl FakeProtocol {
        fn new(answer: bool) -> Arc<Self> {
            Arc::new(Self {
                switches: Mutex::new(Vec::new()),
                answer,
            })
        }
    }

    #[async_trait]
    impl DeviceProtocol for FakeProtocol {
        fn on_packet(&self, _packet: &[u8], _meta: &PacketMeta) -> PacketOutcome {
            PacketOutcome::default()
        }
        async fn set_pairing(&self, on: bool) -> bool {
            self.switches.lock().expect("lock").push(on);
            self.answer
        }
    }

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
            address: &str,
            _sgtin: &str,
            _security_sequence: [u8; 4],
            device_type: &str,
        ) -> Result<(), String> {
            if !device_type.is_empty() {
                self.meta
                    .lock()
                    .expect("lock")
                    .entry(address.to_string())
                    .or_default()
                    .device_type = Some(device_type.to_string());
            }
            Ok(())
        }
        async fn pairing(&self, _address: &str) -> Result<Option<Pairing>, String> {
            Ok(None)
        }
        async fn paired_devices(&self) -> Result<Vec<(String, Pairing)>, String> {
            Ok(self.pairings.clone())
        }
        async fn set_device_meta(
            &self,
            address: &str,
            name: Option<&str>,
            location: Option<&str>,
        ) -> Result<(), String> {
            let mut meta = self.meta.lock().expect("lock");
            let entry = meta.entry(address.to_string()).or_default();
            entry.name = name.map(str::to_string);
            entry.location = location.map(str::to_string);
            Ok(())
        }
        async fn set_device_tags(&self, address: &str, tags: &str) -> Result<(), String> {
            let mut meta = self.meta.lock().expect("lock");
            meta.entry(address.to_string()).or_default().tags = Some(tags.to_string());
            Ok(())
        }
        async fn device_meta(&self) -> Result<Vec<(String, DeviceMeta)>, String> {
            Ok(self
                .meta
                .lock()
                .expect("lock")
                .iter()
                .map(|(address, meta)| (address.clone(), meta.clone()))
                .collect())
        }
        async fn save_location(&self, id: &str, name: &str, kind: &str) -> Result<(), String> {
            let mut rooms = self.locations.lock().expect("lock");
            rooms.retain(|room| room.id != id);
            rooms.push(StoredLocation {
                id: id.to_string(),
                name: name.to_string(),
                kind: kind.to_string(),
            });
            Ok(())
        }
        async fn locations(&self) -> Result<Vec<StoredLocation>, String> {
            Ok(self.locations.lock().expect("lock").clone())
        }
        async fn remove_location(&self, id: &str) -> Result<(), String> {
            self.locations
                .lock()
                .expect("lock")
                .retain(|room| room.id != id);
            Ok(())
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
        let shc = store(vec![
            ("3311cf".to_string(), pairing("3014f7489c59450000008ea6")),
            ("2dcf14".to_string(), pairing("3014f7489c59450000008eb0")),
        ]);
        let controller = StandaloneController::new(shc, None);

        let DeviceResponse(devices) = controller.devices().await.expect("devices");
        // The controller device is first, then the two paired radio devices.
        assert_eq!(devices.len(), 3);
        let radio: Vec<_> = devices
            .iter()
            .filter(|device| device.r#type == "RadioDevice")
            .collect();
        assert_eq!(radio.len(), 2);
        assert_eq!(radio[0].id.as_deref(), Some("3311cf"));
        assert_eq!(radio[0].serial_number, "3014f7489c59450000008ea6");
        assert_eq!(radio[1].id.as_deref(), Some("2dcf14"));
    }

    #[tokio::test]
    async fn the_gateway_presents_itself_as_the_controller() {
        // The UI finds the "Zentrale" by looking for a device of type SHCA. Even with nothing
        // paired, the gateway must still appear as that controller, or the controller, WLAN,
        // factory-reset and add-device pages have no central to work with.
        let controller = StandaloneController::new(store(Vec::new()), None);

        let DeviceResponse(devices) = controller.devices().await.expect("devices");
        let controllers: Vec<_> = devices
            .iter()
            .filter(|device| matches!(device.r#type.as_str(), "SHC" | "SHCA"))
            .collect();
        assert_eq!(controllers.len(), 1, "exactly one controller device");
        let shc = controllers[0];
        assert_eq!(shc.r#type, "SHCA");
        assert_eq!(shc.id.as_deref(), Some(SELF_CONTROLLER_ID));
        assert!(
            shc.config
                .as_ref()
                .and_then(|config| config.name.as_deref())
                .is_some(),
            "the controller device carries a name to show",
        );
    }

    #[tokio::test]
    async fn commands_are_reported_unsupported_until_the_radio_tx_path_exists() {
        // A plain device command (not a search) still has no radio path yet.
        let controller =
            StandaloneController::new(store(Vec::new()), Some(FakeProtocol::new(true)));
        assert!(controller.post_action(ActionPost::default()).await.is_err());
    }

    fn discovery_action(kind: &str) -> ActionPost {
        ActionPost {
            r#type: kind.to_string(),
            target: format!("/device/{SELF_CONTROLLER_ID}"),
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn a_device_search_turns_pairing_on_over_radio() {
        // The UI's "search for devices" reaches the controller as an SHC action; standalone must
        // turn it into radio pairing so the same add-device flow works, no SHC needed.
        let engine = FakeProtocol::new(true);
        let controller = StandaloneController::new(store(Vec::new()), Some(engine.clone()));

        let result = controller
            .post_action(discovery_action("ActivateDeviceDiscovery"))
            .await
            .expect("the search is accepted");
        assert!(matches!(result, LivisResponseType::Ok(_)));
        assert_eq!(*engine.switches.lock().expect("lock"), vec![true]);
    }

    #[tokio::test]
    async fn leaving_the_search_turns_pairing_off() {
        let engine = FakeProtocol::new(true);
        let controller = StandaloneController::new(store(Vec::new()), Some(engine.clone()));

        controller
            .post_action(discovery_action("DeactivateDeviceDiscovery"))
            .await
            .expect("ending the search is accepted");
        assert_eq!(*engine.switches.lock().expect("lock"), vec![false]);
    }

    #[tokio::test]
    async fn a_search_without_an_engine_reports_it_cannot_pair() {
        // The open-source build has no engine: a search must fail clearly, not pretend to pair.
        let controller = StandaloneController::new(store(Vec::new()), None);
        assert!(
            controller
                .post_action(discovery_action("ActivateDeviceDiscovery"))
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn adding_a_paired_device_stores_its_name_and_room() {
        let shc = store(vec![(
            "3311cf".to_string(),
            pairing("3014f7489c59450000008ea6"),
        )]);
        let controller = StandaloneController::new(shc, None);

        // The UI sends the found device back with the name and room the user chose.
        controller
            .create_device(serde_json::json!({
                "id": "3311cf",
                "location": "/location/room-1",
                "config": {"name": "Stehlampe"},
            }))
            .await
            .expect("the device is added");

        let DeviceResponse(devices) = controller.devices().await.expect("devices");
        let device = devices
            .iter()
            .find(|device| device.id.as_deref() == Some("3311cf"))
            .expect("the paired device is listed");
        assert_eq!(
            device.config.as_ref().and_then(|c| c.name.as_deref()),
            Some("Stehlampe")
        );
        assert_eq!(device.location.as_deref(), Some("/location/room-1"));
    }

    #[tokio::test]
    async fn a_paired_device_is_listed_with_its_announced_type() {
        // The device told us its type at pairing (e.g. a pluggable switch), so the UI can show it
        // typed like the original app instead of as a bare radio device.
        let shc = store(vec![(
            "52f43f".to_string(),
            pairing("3014f7489c59450000008ea6"),
        )]);
        shc.remember_pairing("52f43f", "3014f7489c59450000008ea6", [0, 0, 0, 1], "PSS")
            .await
            .unwrap();
        let controller = StandaloneController::new(shc, None);

        let DeviceResponse(devices) = controller.devices().await.expect("devices");
        let device = devices
            .iter()
            .find(|device| device.id.as_deref() == Some("52f43f"))
            .expect("the paired device is listed");
        assert_eq!(device.r#type, "PSS");
    }

    #[tokio::test]
    async fn rooms_can_be_created_listed_and_deleted() {
        // The add-device flow needs to create a room; standalone has no SHC to own one.
        let controller = StandaloneController::new(store(Vec::new()), None);
        controller
            .create_location(LocationResponse {
                config: LocationConfig {
                    name: "Schlafzimmer".to_string(),
                    r#type: "Bedroom".to_string(),
                },
                id: "room-1".to_string(),
                tags: None,
                devices: None,
            })
            .await
            .expect("the room is created");

        let rooms = controller.locations().await.expect("rooms");
        assert_eq!(rooms.len(), 1);
        assert_eq!(rooms[0].id, "room-1");
        assert_eq!(rooms[0].config.name, "Schlafzimmer");

        controller
            .delete_location("room-1".to_string())
            .await
            .expect("the room is deleted");
        assert!(controller.locations().await.expect("rooms").is_empty());
    }
}
