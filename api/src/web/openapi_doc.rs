#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{OpenApi, ToSchema};

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct OidcConfigDoc {
    pub authority: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum AuthModeDoc {
    None,
    Basic,
    Oidc,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiServerConfigDoc {
    pub auth_mode: AuthModeDoc,
    pub basic_auth: bool,
    pub oidc_configured: bool,
    pub oidc_config: Option<OidcConfigDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HashDoc {
    pub hash: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProductDoc {
    pub id: String,
    #[serde(rename = "type")]
    pub r#type: String,
    pub version: Option<String>,
    pub generic: Option<bool>,
    pub provisioned: Option<bool>,
    pub config: Option<Value>,
    pub state: Option<Value>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventDeliveryDoc {
    pub event_seq: i64,
    pub event_type: String,
    pub event_version: i32,
    pub aggregate_id: String,
    pub payload: Value,
    pub occurred_at: String,
    pub handler: String,
    pub status: String,
    pub attempts: i32,
    pub next_attempt_at: String,
    pub last_error: Option<String>,
}

/// An event of the controller the gateway has no type for.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UnrecognizedEventDoc {
    pub id: i64,
    pub received_at: String,
    /// `malformed`, `unknown_properties` or `unknown_data`.
    pub reason: String,
    pub event_type: Option<String>,
    pub source: Option<String>,
    /// The event as the controller sent it; a text when it was no JSON.
    pub payload: Value,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct EventStatsDoc {
    pub pending: i64,
    pub processing: i64,
    pub done: i64,
    pub failed: i64,
    pub dead: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SunTimesDoc {
    pub geo_location: String,
    pub latitude: f64,
    pub longitude: f64,
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
    pub next_sunrise: Option<String>,
    pub next_sunset: Option<String>,
    pub next_event_name: Option<String>,
    pub next_event_at: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct UsbStorageDoc {
    pub external_storage: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityHistoryDoc {
    pub event_type: String,
    pub event_time: String,
    pub data_name: String,
    pub data_value: String,
    pub entity_id: String,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct LocationDoc {
    pub id: String,
    pub config: Value,
    pub tags: Option<Value>,
    pub devices: Option<Vec<String>>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MessagePropertiesDoc {
    pub device_location: Option<String>,
    pub device_name: Option<String>,
    pub device_serial: Option<String>,
    pub namespace: Option<String>,
    pub requester_info: Option<String>,
    pub shc_remote_reboot_reason: Option<String>,
    pub read: Option<bool>,
    pub change_reason: Option<String>,
    pub expires_after_minutes: Option<i32>,
    pub timestamp: Option<String>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct MessageResponseDoc {
    pub id: String,
    #[serde(rename = "type")]
    pub r#type: String,
    pub class: Option<String>,
    pub namespace: Option<String>,
    pub timestamp: String,
    pub read: bool,
    pub devices: Option<Vec<String>>,
    pub messages: Option<Vec<String>>,
    pub capabilities: Option<Vec<String>>,
    pub properties: Option<MessagePropertiesDoc>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct MessageReadDoc {
    pub read: bool,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct EmailSettingsDoc {
    pub server_address: String,
    pub server_port_number: i32,
    pub email_username: String,
    pub email_password: String,
    pub recipient_list: Vec<String>,
    pub notifications_device_unreachable: bool,
    pub notification_device_low_battery: bool,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HomeSetupConfigDoc {
    pub country: String,
    pub geo_location: String,
    pub household_type: String,
    pub living_area: i32,
    pub name: String,
    pub number_of_floors: i32,
    pub number_of_persons: i32,
    pub post_code: String,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct HomeSetupDoc {
    pub config: HomeSetupConfigDoc,
    pub id: Option<String>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct EmailTestDoc {
    pub result: String,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct TelegramProviderConfigDoc {
    pub bot_token: String,
    pub chat_id: String,
    pub message_thread_id: Option<i64>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct WebhookProviderConfigDoc {
    pub url: String,
    pub bearer_token: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NotificationProviderConfigDoc {
    Telegram(TelegramProviderConfigDoc),
    Webhook(WebhookProviderConfigDoc),
}

impl Default for NotificationProviderConfigDoc {
    fn default() -> Self {
        Self::Telegram(TelegramProviderConfigDoc::default())
    }
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct SentrySettingsDoc {
    pub enabled: bool,
    pub monitored_device_ids: Vec<String>,
    pub provider: NotificationProviderConfigDoc,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct SentryTestDoc {
    pub result: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct LoginRequestDoc {
    pub username: String,
    pub password: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStateEntryDoc {
    /// Capability value; type depends on the capability (bool, number, string, ...)
    pub value: Value,
    pub last_changed: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct DeviceStateDoc {
    pub id: String,
    /// Map of state key (e.g. "onState", "isReachable") to its current value
    pub state: std::collections::HashMap<String, DeviceStateEntryDoc>,
}

#[utoipa::path(
    post,
    path = "/action",
    request_body = Value,
    responses(
        (status = 200, description = "LIVISI action result", body = Value),
        (status = 400, description = "LIVISI rejected the action", body = Value)
    )
)]
fn post_action_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShcLoggingRequestDoc {
    /// "core" (controller, time-limited) or "cosip" (CoSip add-in, explicit level).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// core: minutes after which the controller returns to its normal level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_after_minutes: Option<u32>,
    /// core: optional module/add-in to raise the level for; empty means all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// cosip: Serilog level 0=Verbose, 1=Debug, 2=Information, 3=Warning, 4=Error, 5=Fatal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
    /// cosip: LoggingGroups member to raise (DeviceCommunication, BackendCommunication, Configuration, StartupInitializationUpdate); defaults to DeviceCommunication.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logging_group: Option<String>,
}

#[utoipa::path(
    post,
    path = "/shc/logging",
    request_body = ShcLoggingRequestDoc,
    responses(
        (status = 200, description = "SHC accepted the logging change", body = Value),
        (status = 409, description = "The controller is not known yet", body = Value),
        (status = 400, description = "SHC rejected the action", body = Value)
    )
)]
fn set_shc_logging_doc() {}

#[utoipa::path(
    post,
    path = "/login",
    request_body = LoginRequestDoc,
    responses(
        (status = 200, description = "Login successful", body = String),
        (status = 400, description = "Login endpoint only available in basic auth mode", body = String),
        (status = 401, description = "Username or password incorrect", body = String),
        (status = 429, description = "Too many attempts", body = String)
    )
)]
fn post_login_doc() {}

#[utoipa::path(
    get,
    path = "/device/states",
    responses((status = 200, description = "Live device states from LIVISI", body = [DeviceStateDoc]))
)]
fn get_device_states_doc() {}

#[utoipa::path(
    get,
    path = "/api/server",
    responses((status = 200, description = "Server config", body = ApiServerConfigDoc))
)]
fn get_api_server_doc() {}

#[utoipa::path(
    get,
    path = "/api/all",
    responses((status = 200, description = "All aggregated API data", body = Value))
)]
fn get_api_all_doc() {}

/// The wording of one message type per language, placeholders (`{DeviceName}` …) still in it.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct MessageTemplateDoc {
    pub title: std::collections::BTreeMap<String, String>,
    pub body: std::collections::BTreeMap<String, String>,
    pub icon: Option<String>,
}

/// Keyed `<product type>-<message type>` or `<product type>-<device type>-<message type>`.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct MessageTemplatesDoc {
    pub templates: std::collections::BTreeMap<String, MessageTemplateDoc>,
}

#[utoipa::path(
    get,
    path = "/message-templates",
    responses(
        (status = 200, description = "The wording of the controller's messages, from its plugins", body = MessageTemplatesDoc),
        (status = 502, description = "The plugins of the controller are not reachable")
    )
)]
fn get_message_templates_doc() {}

#[utoipa::path(
    get,
    path = "/status",
    responses((status = 200, description = "System status", body = Value))
)]
fn get_status_doc() {}

#[utoipa::path(
    get,
    path = "/product",
    responses((status = 200, description = "Installed products/drivers", body = [ProductDoc]))
)]
fn get_product_doc() {}

#[utoipa::path(
    get,
    path = "/product/hash",
    responses((status = 200, description = "Product hash", body = HashDoc))
)]
fn get_product_hash_doc() {}

#[utoipa::path(
    get,
    path = "/service/sun-times",
    responses((status = 200, description = "Sunrise / sunset times", body = SunTimesDoc))
)]
fn get_sun_times_doc() {}

#[utoipa::path(
    get,
    path = "/interaction",
    responses((status = 200, description = "Interactions", body = Value))
)]
fn get_interactions_doc() {}

#[utoipa::path(
    get,
    path = "/interaction/{id}",
    params(("id" = String, Path, description = "Interaction id")),
    responses((status = 200, description = "Single interaction", body = Value))
)]
fn get_interaction_doc() {}

#[utoipa::path(
    post,
    path = "/interaction",
    request_body = Value,
    responses((status = 200, description = "Created interaction", body = Value))
)]
fn post_interaction_doc() {}

#[utoipa::path(
    delete,
    path = "/interaction/{id}",
    params(("id" = String, Path, description = "Interaction id")),
    responses((status = 200, description = "Interaction deleted"))
)]
fn delete_interaction_doc() {}

#[utoipa::path(
    put,
    path = "/interaction/{id}",
    params(("id" = String, Path, description = "Interaction id")),
    request_body = Value,
    responses((status = 200, description = "Updated interaction", body = Value))
)]
fn put_interaction_doc() {}

#[utoipa::path(
    post,
    path = "/product/{product_type}/install",
    params(("product_type" = String, Path, description = "Product type, e.g. CosipDevices.RWE")),
    responses((status = 200, description = "Driver installed on the controller", body = Value))
)]
fn install_product_doc() {}

#[utoipa::path(
    post,
    path = "/device",
    request_body = Value,
    responses((status = 200, description = "Device added to the controller", body = Value))
)]
fn post_device_doc() {}

#[utoipa::path(
    put,
    path = "/device/{id}",
    params(("id" = String, Path, description = "Device id")),
    request_body = Value,
    responses((status = 200, description = "Stored device", body = Value))
)]
fn put_device_doc() {}

#[utoipa::path(
    delete,
    path = "/device/{id}",
    params(("id" = String, Path, description = "Device id")),
    responses((status = 200, description = "Removed device", body = Value))
)]
fn delete_device_doc() {}

#[utoipa::path(
    get,
    path = "/capability/{id}",
    params(("id" = String, Path, description = "Capability id")),
    responses((status = 200, description = "The capability with all its settings", body = Value))
)]
fn get_capability_doc() {}

#[utoipa::path(
    put,
    path = "/capability/{id}/config",
    params(("id" = String, Path, description = "Capability id")),
    request_body(content = Value, description = "The settings to change; the others stay as they are"),
    responses((status = 204, description = "The controller took over the settings"))
)]
fn put_capability_config_doc() {}

#[utoipa::path(
    post,
    path = "/interaction/{id}/trigger",
    params(("id" = String, Path, description = "Interaction id")),
    responses((status = 200, description = "Trigger result", body = Value))
)]
fn trigger_interaction_doc() {}

#[utoipa::path(
    get,
    path = "/message",
    responses((status = 200, description = "Messages", body = [MessageResponseDoc]))
)]
fn get_messages_doc() {}

#[utoipa::path(
    get,
    path = "/location",
    responses((status = 200, description = "Locations", body = [LocationDoc]))
)]
fn get_locations_doc() {}

#[utoipa::path(
    post,
    path = "/location",
    request_body = LocationDoc,
    responses((status = 200, description = "Location created", body = LocationDoc))
)]
fn post_location_doc() {}

#[utoipa::path(
    get,
    path = "/location/{id}",
    params(("id" = String, Path, description = "Location id")),
    responses((status = 200, description = "Single location", body = LocationDoc))
)]
fn get_location_doc() {}

#[utoipa::path(
    put,
    path = "/location/{id}",
    params(("id" = String, Path, description = "Location id")),
    request_body = LocationDoc,
    responses((status = 200, description = "Location updated", body = LocationDoc))
)]
fn put_location_doc() {}

#[utoipa::path(
    delete,
    path = "/location/{id}",
    params(("id" = String, Path, description = "Location id")),
    responses((status = 200, description = "Location deleted", body = LocationDoc))
)]
fn delete_location_doc() {}

#[utoipa::path(
    get,
    path = "/message/{message_id}",
    params(("message_id" = String, Path, description = "Message id")),
    responses((status = 200, description = "Single message", body = MessageResponseDoc))
)]
fn get_message_doc() {}

#[utoipa::path(
    put,
    path = "/message/{message_id}",
    params(("message_id" = String, Path, description = "Message id")),
    request_body = MessageReadDoc,
    responses((status = 200, description = "Message updated", body = MessageResponseDoc))
)]
fn put_message_doc() {}

#[utoipa::path(
    delete,
    path = "/message/{message_id}",
    params(("message_id" = String, Path, description = "Message id")),
    responses((status = 200, description = "Message deleted"))
)]
fn delete_message_doc() {}

#[utoipa::path(
    get,
    path = "/usb_storage",
    responses((status = 200, description = "USB storage status", body = UsbStorageDoc))
)]
fn get_usb_storage_doc() {}

#[utoipa::path(
    get,
    path = "/unmount",
    responses((status = 200, description = "USB unmounted", body = String))
)]
fn unmount_doc() {}

#[utoipa::path(
    get,
    path = "/home/setup",
    responses((status = 200, description = "Setup of the home", body = HomeSetupDoc))
)]
fn get_home_setup_doc() {}

#[utoipa::path(
    put,
    path = "/home/setup",
    request_body = HomeSetupDoc,
    responses((status = 200, description = "Setup of the home written"))
)]
fn put_home_setup_doc() {}

#[utoipa::path(
    get,
    path = "/email/settings",
    responses((status = 200, description = "Email settings", body = EmailSettingsDoc))
)]
fn get_email_settings_doc() {}

#[utoipa::path(
    put,
    path = "/email/settings",
    request_body = EmailSettingsDoc,
    responses((status = 200, description = "Email settings updated"))
)]
fn put_email_settings_doc() {}

#[utoipa::path(
    get,
    path = "/email/test",
    responses((status = 200, description = "Email test result", body = EmailTestDoc))
)]
fn get_email_test_doc() {}

#[utoipa::path(
    get,
    path = "/sentry/settings",
    responses((status = 200, description = "Sentry settings", body = SentrySettingsDoc))
)]
fn get_sentry_settings_doc() {}

#[utoipa::path(
    put,
    path = "/sentry/settings",
    request_body = SentrySettingsDoc,
    responses((status = 200, description = "Sentry settings updated", body = SentrySettingsDoc))
)]
fn put_sentry_settings_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RestoreDeviceDoc {
    pub serial: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub room: Option<String>,
    /// `present`, `waiting`, `including`, `configured`, `failed` or `manual`.
    pub status: String,
    /// Why it failed, for `failed`.
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RestoreScenarioDoc {
    pub name: String,
    /// `present`, `waiting` (until its devices are back), `including`, `configured` or `failed`.
    pub status: String,
    /// Why it failed, for `failed`.
    pub reason: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RestoreDoc {
    /// The id of the restore; `null` for the plan before any restore.
    pub id: Option<u64>,
    pub running: bool,
    /// How many devices are still to be reset.
    pub open: u32,
    pub devices: Vec<RestoreDeviceDoc>,
    pub scenarios: Vec<RestoreScenarioDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RestoreErrorDoc {
    pub error: String,
    /// `NOTHING_SAVED`, `NOTHING_TO_RESTORE`, `ALREADY_RUNNING`, `NOTHING_RUNNING` or `UPSTREAM_FAILED`.
    pub code: String,
}

#[utoipa::path(
    get,
    path = "/restore",
    responses(
        (status = 200, description = "The running restore or the last one; before any, what a restore would do", body = RestoreDoc),
        (status = 404, description = "No saved configuration with devices", body = RestoreErrorDoc),
        (status = 502, description = "The controller did not answer", body = RestoreErrorDoc)
    )
)]
fn get_restore_doc() {}

#[utoipa::path(
    post,
    path = "/restore/start",
    responses(
        (status = 200, description = "The controller looks for devices; each reset device gets its old name and room", body = RestoreDoc),
        (status = 404, description = "No saved configuration with devices", body = RestoreErrorDoc),
        (status = 409, description = "Already running, or nothing left to restore", body = RestoreErrorDoc),
        (status = 502, description = "The controller did not answer", body = RestoreErrorDoc)
    )
)]
fn start_restore_doc() {}

#[utoipa::path(
    post,
    path = "/restore/stop",
    responses(
        (status = 200, description = "The search is off", body = RestoreDoc),
        (status = 404, description = "No restore has run", body = RestoreErrorDoc),
        (status = 502, description = "The controller did not answer", body = RestoreErrorDoc)
    )
)]
fn stop_restore_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ReceiverAnswerDoc {
    /// `null` while the port for it is not open (`RADIO_PORT`).
    pub receiver: Option<ReceiverDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ReceiverDoc {
    pub port: u16,
    /// The key that has to be entered on the receiver.
    pub key: String,
    /// The receiver that is connected.
    pub board: Option<ReceiverBoardDoc>,
    /// What was heard last, the newest first.
    pub packets: Vec<ReceiverPacketDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReceiverBoardDoc {
    pub address: String,
    pub connected_at: String,
    /// The strongest signal in the last ten seconds, packet or not.
    pub strongest_dbm: Option<i16>,
    /// Packets the receiver had to throw away while it was not connected.
    pub lost: u32,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ReceiverPacketDoc {
    pub number: u64,
    pub at: String,
    /// `null` for an answer in the recording of another packet.
    pub dbm: Option<i16>,
    /// What the device sent, still encrypted; `null` when the checksum is wrong.
    pub content: Option<String>,
    /// The recording it was found in: the bytes on air after the preamble.
    pub raw: String,
}

#[utoipa::path(
    get,
    path = "/receiver",
    responses((status = 200, description = "The radio receiver and what it heard last", body = ReceiverAnswerDoc))
)]
fn get_receiver_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceKeyDoc {
    pub serial_no: String,
    pub sgtin: String,
    /// The paired device with this serial number; `null` when there is none.
    pub device: Option<PairedDeviceDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PairedDeviceDoc {
    pub id: String,
    pub name: String,
    pub room: Option<String>,
    pub r#type: String,
    pub serial_no: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceKeysDoc {
    /// The devices a key is stored for; the keys themselves are not listed.
    pub devices: Vec<DeviceKeyDoc>,
    /// The paired devices that come with a key, but no key is stored for them.
    pub missing: Vec<PairedDeviceDoc>,
    /// Whether the devices of the home are known; if not, a key without a device says nothing.
    pub home_known: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct DeviceKeysStoredDoc {
    pub stored: u32,
}

#[utoipa::path(
    get,
    path = "/device-keys",
    responses((status = 200, description = "The devices a key is stored for, without the keys", body = DeviceKeysDoc))
)]
fn get_device_keys_doc() {}

#[utoipa::path(
    put,
    path = "/device-keys",
    request_body(content = String, content_type = "text/csv", description = "The list with the header `SGTIN,SerialNo,Key`"),
    responses(
        (status = 200, description = "How many devices were stored; a stored device gets the new key", body = DeviceKeysStoredDoc),
        (status = 400, description = "The list cannot be read; nothing was stored", body = String)
    )
)]
fn put_device_keys_doc() {}

#[utoipa::path(
    get,
    path = "/device-keys/export",
    responses((status = 200, description = "The stored list as a CSV file, with the keys", body = String, content_type = "text/csv"))
)]
fn export_device_keys_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExposureDeviceDoc {
    pub id: String,
    pub name: String,
    pub room: Option<String>,
    pub abilities: Vec<String>,
    pub reachable: bool,
    pub selected: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExposureListDoc {
    pub devices: Vec<ExposureDeviceDoc>,
    /// Whether the protocol is switched on.
    pub active: bool,
    /// What a controller needs to pair, once the protocol has made it; `null` before.
    pub pairing: Option<ExposurePairingDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExposurePairingDoc {
    /// The code a person types into a controller, e.g. `3497-011-2332`.
    #[serde(rename = "manualCode")]
    pub manual_code: String,
    /// The text of the QR code a controller scans: `MT:...` for Matter, `X-HM://...` for HomeKit.
    #[serde(rename = "qrText")]
    pub qr_text: Option<String>,
    /// The side length of the QR code in modules.
    #[serde(rename = "qrSize")]
    pub qr_size: Option<u32>,
    /// The modules of the QR code row by row, one character each: `1` dark, `0` light.
    #[serde(rename = "qrModules")]
    pub qr_modules: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExposureSwitchDoc {
    pub enabled: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum WeatherValueDoc {
    Temperature,
    Wind,
    Rain,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleTriggerDoc {
    /// °C, gusts in km/h or mm per hour, above or below a limit.
    Weather {
        value: WeatherValueDoc,
        above: bool,
        limit: f64,
    },
    /// Cents per kWh on the exchange.
    PriceBelow {
        cents: f64,
    },
    CheapestHours {
        hours: u8,
    },
    /// While an event with this text in its title runs.
    Calendar {
        text: String,
    },
    /// A POST to `/hooks/{secret}`. The gateway makes the secret.
    Webhook {
        secret: String,
    },
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuleActionDoc {
    Switch { device: String, on: bool },
    Temperature { device: String, celsius: f32 },
    Scenario { id: String },
    Message { text: String, push: bool, sms: bool },
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RuleDoc {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger: RuleTriggerDoc,
    /// When it begins to be so.
    pub actions: Vec<RuleActionDoc>,
    /// When it is over.
    pub afterwards: Vec<RuleActionDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RuleStateDoc {
    pub rule: RuleDoc,
    /// Whether it is so now; `null` while that is not known.
    pub holds: Option<bool>,
    pub acted_at: Option<String>,
    /// What did not work the last time.
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RuleSourcesDoc {
    /// Address of an iCalendar file; empty for none.
    pub calendar: String,
    /// Zone of the power exchange, e.g. DE-LU.
    pub price_zone: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct RulesDoc {
    pub rules: Vec<RuleStateDoc>,
    pub sources: RuleSourcesDoc,
    /// What is wrong with the sources.
    pub problems: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/rules",
    responses((status = 200, description = "The rules of the gateway and how they are doing", body = RulesDoc))
)]
fn get_rules_doc() {}

#[utoipa::path(
    put,
    path = "/rules/{id}",
    params(("id" = String, Path, description = "Id of the rule, chosen by the caller")),
    request_body = RuleDoc,
    responses((status = 200, description = "The rule as it is kept", body = RuleDoc), (status = 400, description = "Not complete"))
)]
fn put_rule_doc() {}

#[utoipa::path(
    delete,
    path = "/rules/{id}",
    params(("id" = String, Path, description = "Id of the rule")),
    responses((status = 204, description = "Removed"), (status = 404, description = "No such rule"))
)]
fn delete_rule_doc() {}

#[utoipa::path(
    post,
    path = "/rules/{id}/run",
    params(("id" = String, Path, description = "Id of the rule")),
    responses((status = 204, description = "Everything was done"), (status = 404, description = "No such rule"), (status = 502, description = "Something did not work"))
)]
fn run_rule_doc() {}

#[utoipa::path(
    put,
    path = "/rules/sources",
    request_body = RuleSourcesDoc,
    responses((status = 204, description = "Kept"), (status = 400, description = "Not an address or not a zone"))
)]
fn put_rule_sources_doc() {}

#[utoipa::path(
    post,
    path = "/hooks/{secret}",
    params(("secret" = String, Path, description = "The secret of a rule with a webhook")),
    responses((status = 204, description = "The rule was run"), (status = 404, description = "No such rule"), (status = 502, description = "Something did not work"))
)]
fn call_webhook_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct WatchdogSettingsDoc {
    /// Whether the controller answers.
    pub controller: bool,
    /// Whether the controller reaches the devices.
    pub devices: bool,
    /// Whether a room gets warm when it should.
    pub heating: bool,
    pub push: bool,
    pub sms: bool,
    /// Through the provider of sentry mode, whether or not that is armed.
    pub sentry: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum TroubleKindDoc {
    Controller,
    Device,
    Heating,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct TroubleDoc {
    pub kind: TroubleKindDoc,
    /// Id of the device; empty for the controller.
    pub device: String,
    pub name: String,
    pub room: Option<String>,
    pub since: String,
    /// Whether it lasted long enough for a message.
    pub told: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct WatchdogDoc {
    pub settings: WatchdogSettingsDoc,
    pub troubles: Vec<TroubleDoc>,
}

#[utoipa::path(
    get,
    path = "/watchdog",
    responses((status = 200, description = "What does not work right now, and what is watched", body = WatchdogDoc))
)]
fn get_watchdog_doc() {}

#[utoipa::path(
    put,
    path = "/watchdog",
    request_body = WatchdogSettingsDoc,
    responses((status = 200, description = "The settings are kept", body = WatchdogDoc))
)]
fn put_watchdog_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MqttDoc {
    /// Empty while there is none.
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub username: String,
    /// The password itself is never shown.
    pub has_password: bool,
    pub connected: bool,
    /// Why there is no connection, if it was tried.
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct MqttSettingsDoc {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    pub username: String,
    /// Without it the known one stays, as long as the host does.
    pub password: Option<String>,
}

#[utoipa::path(
    get,
    path = "/mqtt/settings",
    responses((status = 200, description = "The MQTT broker and the connection to it", body = MqttDoc))
)]
fn get_mqtt_doc() {}

#[utoipa::path(
    put,
    path = "/mqtt/settings",
    request_body = MqttSettingsDoc,
    responses((status = 200, description = "Kept; the connection is made anew", body = MqttDoc), (status = 400, description = "No host or no port"))
)]
fn put_mqtt_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct ExposureSelectionDoc {
    pub selected: bool,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct MatterPairingWindowDoc {
    pub result: String,
}

#[utoipa::path(
    get,
    path = "/exposure/{protocol}",
    params(("protocol" = String, Path, description = "The protocol, e.g. matter")),
    responses(
        (status = 200, description = "Devices that can be offered to the protocol", body = ExposureListDoc),
        (status = 404, description = "Unknown protocol")
    )
)]
fn get_exposure_doc() {}

#[utoipa::path(
    put,
    path = "/exposure/{protocol}",
    params(("protocol" = String, Path, description = "The protocol, e.g. matter")),
    request_body = ExposureSwitchDoc,
    responses(
        (status = 200, description = "The protocol was switched on or off", body = ExposureSwitchDoc),
        (status = 404, description = "Unknown protocol")
    )
)]
fn put_exposure_switch_doc() {}

#[utoipa::path(
    post,
    path = "/exposure/matter/pairing-window",
    responses(
        (status = 200, description = "A fresh commissioning window is open", body = MatterPairingWindowDoc),
        (status = 409, description = "Matter is not switched on"),
        (status = 502, description = "rs-matter refused to open the window")
    )
)]
fn post_reopen_matter_pairing_window_doc() {}

#[utoipa::path(
    put,
    path = "/exposure/{protocol}/{device}",
    params(
        ("protocol" = String, Path, description = "The protocol, e.g. matter"),
        ("device" = String, Path, description = "The device id")
    ),
    request_body = ExposureSelectionDoc,
    responses(
        (status = 200, description = "Selection changed", body = ExposureSelectionDoc),
        (status = 404, description = "Unknown protocol or device")
    )
)]
fn put_exposure_doc() {}

#[utoipa::path(
    post,
    path = "/sentry/test",
    responses((status = 200, description = "Sentry notification test result", body = SentryTestDoc))
)]
fn post_sentry_test_doc() {}

/// `Changed`, `Equal` (`value`), `Greater` and `Less` (`value`), or `Between` (`min` and `max`).
#[derive(Serialize, Deserialize, ToSchema)]
pub struct MessageTriggerDoc {
    pub capability: String,
    /// Something that happens and leaves no state behind, `MotionDetected` for example.
    pub event: Option<String>,
    pub property: String,
    pub operator: String,
    pub value: Option<serde_json::Value>,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct MessageDoc {
    pub id: String,
    pub name: String,
    pub text: String,
    pub enabled: bool,
    pub trigger: MessageTriggerDoc,
    /// Id of the scenario that sends the message, if it belongs to one.
    pub scenario: Option<String>,
    pub push: bool,
    pub sms: bool,
    pub pause_seconds: u32,
}

/// The state that a scenario switches on to send a message; `device` is also the id of the message.
#[derive(Serialize, Deserialize, ToSchema)]
pub struct SignalDoc {
    pub device: String,
    pub capability: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PushDeviceDoc {
    /// The first 16 bytes of the SHA-256 of the subscription's endpoint, in hex.
    pub id: String,
    pub name: String,
    pub added_at: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PushDoc {
    pub public_key: String,
    pub devices: Vec<PushDeviceDoc>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SmsDoc {
    pub has_api_key: bool,
    pub sender: String,
    pub recipients: Vec<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct NotificationsDoc {
    pub messages: Vec<MessageDoc>,
    pub push: PushDoc,
    pub sms: SmsDoc,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct SmsUpdateDoc {
    /// Without one the stored key stays.
    pub api_key: Option<String>,
    pub sender: String,
    pub recipients: Vec<String>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PushRegistrationDoc {
    pub name: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct TestMessageDoc {
    pub title: String,
    pub text: String,
    pub push: bool,
    pub sms: bool,
}

#[utoipa::path(
    get,
    path = "/notifications",
    responses((status = 200, description = "Messages, devices and the SMS account", body = NotificationsDoc))
)]
fn get_notifications_doc() {}

#[utoipa::path(
    put,
    path = "/notifications/messages/{id}",
    params(("id" = String, Path, description = "Id of the message, given by the client")),
    request_body = MessageDoc,
    responses((status = 204, description = "Done"), (status = 400, description = "Not acceptable"))
)]
fn put_message_rule_doc() {}

#[utoipa::path(
    delete,
    path = "/notifications/messages/{id}",
    params(("id" = String, Path, description = "Id of the message, given by the client")),
    responses((status = 204, description = "Done"), (status = 404, description = "There is no such entry"))
)]
fn delete_message_rule_doc() {}

#[utoipa::path(
    put,
    path = "/notifications/sms",
    request_body = SmsUpdateDoc,
    responses((status = 204, description = "Done"), (status = 400, description = "Not acceptable"))
)]
fn put_sms_doc() {}

#[utoipa::path(
    post,
    path = "/notifications/signals",
    responses((status = 201, description = "A state for a message of a scenario", body = SignalDoc), (status = 424, description = "The controller did not set it up in time"))
)]
fn create_signal_doc() {}

#[utoipa::path(
    post,
    path = "/notifications/push",
    request_body = PushRegistrationDoc,
    responses((status = 204, description = "Done"), (status = 400, description = "Not acceptable"))
)]
fn register_push_doc() {}

#[utoipa::path(
    delete,
    path = "/notifications/push/{device}",
    params(("device" = String, Path, description = "Id of the device")),
    responses((status = 204, description = "Done"), (status = 404, description = "There is no such entry"))
)]
fn forget_push_doc() {}

#[utoipa::path(
    post,
    path = "/notifications/test",
    request_body = TestMessageDoc,
    responses((status = 204, description = "Done"), (status = 400, description = "Not acceptable"), (status = 424, description = "The push service or the SMS provider refused"))
)]
fn send_test_message_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct EnergyPointDoc {
    pub time: String,
    /// kWh for energy, W for power, Wh or % for a battery.
    pub value: f64,
    /// In euros, if there is a tariff.
    pub cost: Option<f64>,
}

#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HeatingReportDoc {
    /// Id of the room.
    pub location: String,
    pub name: String,
    /// How long the room takes for one degree; `null` with too few examples.
    pub minutes_per_degree: Option<f64>,
    /// How warm it usually is when the target is raised.
    pub usual_start: Option<f64>,
    pub warm_ups: u32,
    pub has_windows: bool,
    /// How long it was heated with a window open, without the first ten minutes of each time.
    pub window_minutes: i64,
    pub window_times: u32,
    /// Whether the heating begins early enough to be warm when the plan says so.
    pub preheat: bool,
    /// When it did so last.
    pub preheated_at: Option<DateTime<Utc>>,
}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct PreheatDoc {
    pub enabled: bool,
}

#[utoipa::path(
    get,
    path = "/heating-report",
    params(("days" = Option<i64>, Query, description = "How many days back; 30 without it, 366 at most")),
    responses((status = 200, description = "What the history says about the heating, by room", body = Vec<HeatingReportDoc>), (status = 400, description = "Not a number of days"))
)]
fn get_heating_report_doc() {}

#[utoipa::path(
    put,
    path = "/heating-report/{location}/preheat",
    params(("location" = String, Path, description = "Id of the room")),
    request_body = PreheatDoc,
    responses((status = 200, description = "The room is heated early, or not any more", body = PreheatDoc), (status = 404, description = "No such room with a heating"))
)]
fn put_preheat_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct HistoryPointDoc {
    pub time: DateTime<Utc>,
    /// 1 and 0 stand for on and off.
    pub value: f64,
}

#[utoipa::path(
    get,
    path = "/history",
    params(
        ("capability" = String, Query, description = "Id of the capability"),
        ("property" = String, Query, description = "Which of its values, e.g. temperature"),
        ("start" = String, Query, description = "RFC 3339"),
        ("end" = String, Query, description = "RFC 3339")
    ),
    responses(
        (status = 200, description = "What the gateway recorded, in the order of time; means over a stretch for a long period", body = Vec<HistoryPointDoc>),
        (status = 400, description = "Not a valid period"),
        (status = 404, description = "No such capability")
    )
)]
fn get_history_doc() {}

#[utoipa::path(
    get,
    path = "/energy-history",
    params(
        ("kind" = String, Query, description = "energy, power or storage"),
        ("flow" = Option<String>, Query, description = "supply, feedin, generation, selfconsumption, twoway or chargedischarge; not for storage"),
        ("step" = Option<String>, Query, description = "fifteenminutes, day, month or year; for energy only"),
        ("meter" = String, Query, description = "The meter's id or the device's serial number"),
        ("start" = String, Query, description = "RFC 3339"),
        ("end" = String, Query, description = "RFC 3339")
    ),
    responses((status = 200, description = "The values in the order of time", body = Vec<EnergyPointDoc>), (status = 400, description = "Not a valid question"))
)]
fn get_energy_history_doc() {}

#[derive(Serialize, Deserialize, ToSchema)]
pub struct CameraImageDoc {
    pub id: String,
    pub timestamp: String,
    /// The scenario that asked for it, if there was one.
    pub description: Option<String>,
    /// The picture as a `data:` address; none if the controller has lost it.
    pub data: Option<String>,
}

#[utoipa::path(
    get,
    path = "/image",
    params(
        ("camera" = String, Query, description = "Id of the camera's capability"),
        ("page" = Option<u32>, Query, description = "From 1, with 12 pictures each")
    ),
    responses((status = 200, description = "Small pictures, the newest first", body = Vec<CameraImageDoc>), (status = 400, description = "No valid id"))
)]
fn get_camera_images_doc() {}

#[utoipa::path(
    get,
    path = "/image/{id}",
    params(("id" = String, Path, description = "Id of the picture")),
    responses((status = 200, description = "The picture in full size", body = CameraImageDoc))
)]
fn get_camera_image_doc() {}

#[utoipa::path(
    delete,
    path = "/image/{id}",
    params(("id" = String, Path, description = "Id of the picture")),
    responses((status = 204, description = "Deleted"))
)]
fn delete_camera_image_doc() {}

#[utoipa::path(
    get,
    path = "/events/stats",
    responses((status = 200, description = "Number of event deliveries per status", body = EventStatsDoc))
)]
fn get_event_stats_doc() {}

#[utoipa::path(
    get,
    path = "/events/deliveries",
    params(
        ("status" = Option<String>, Query, description = "pending, processing, done, failed or dead"),
        ("limit" = Option<i64>, Query, description = "At most this many deliveries, newest first (default 100, max 500)")
    ),
    responses(
        (status = 200, description = "Event deliveries", body = Vec<EventDeliveryDoc>),
        (status = 400, description = "Unknown status")
    )
)]
fn get_event_deliveries_doc() {}

#[utoipa::path(
    get,
    path = "/events/unrecognized",
    responses((status = 200, description = "Events of the controller the gateway has no type for, newest first; the newest 20 of each kind are kept", body = Vec<UnrecognizedEventDoc>))
)]
fn get_unrecognized_events_doc() {}

#[utoipa::path(
    post,
    path = "/events/deliveries/{event_seq}/{handler}/retry",
    params(
        ("event_seq" = i64, Path, description = "Sequence number of the event"),
        ("handler" = String, Path, description = "Name of the handler")
    ),
    responses(
        (status = 204, description = "The delivery is queued again"),
        (status = 404, description = "No failed or dead delivery for this event and handler")
    )
)]
fn post_event_delivery_retry_doc() {}

#[utoipa::path(
    get,
    path = "/data/capability",
    params(
        ("entityId" = String, Query, description = "Entity id with capability suffix"),
        ("start" = String, Query, description = "Start timestamp ISO-8601"),
        ("end" = String, Query, description = "End timestamp ISO-8601"),
        ("page" = Option<i32>, Query, description = "Page number"),
        ("pagesize" = Option<i32>, Query, description = "Page size"),
        ("eventType" = Option<String>, Query, description = "Event type")
    ),
    responses((status = 200, description = "Capability history", body = [CapabilityHistoryDoc]))
)]
fn get_capability_history_doc() {}

/// One local access token the SHC issued to a local client (`GET /localtoken`).
/// The SHC's own local-access mechanism, unrelated to the gateway's Keycloak login.
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LocalTokenDoc {
    pub id: String,
    pub client_id: String,
    pub permissions: String,
    pub status: String,
}

#[utoipa::path(
    get,
    path = "/localtoken",
    responses((status = 200, description = "Local access tokens the SHC issued to local clients", body = [LocalTokenDoc]))
)]
fn get_local_tokens_doc() {}

#[derive(OpenApi)]
#[openapi(
    paths(
        post_action_doc,
        set_shc_logging_doc,
        post_login_doc,
        get_device_states_doc,
        get_api_server_doc,
        get_api_all_doc,
        get_message_templates_doc,
        get_status_doc,
        get_product_doc,
        get_product_hash_doc,
        get_sun_times_doc,
        get_interactions_doc,
        get_interaction_doc,
        put_interaction_doc,
        post_interaction_doc,
        delete_interaction_doc,
        install_product_doc,
        post_device_doc,
        put_device_doc,
        delete_device_doc,
        get_capability_doc,
        put_capability_config_doc,
        trigger_interaction_doc,
        get_locations_doc,
        post_location_doc,
        get_location_doc,
        put_location_doc,
        delete_location_doc,
        get_messages_doc,
        get_message_doc,
        put_message_doc,
        delete_message_doc,
        get_usb_storage_doc,
        unmount_doc,
        get_home_setup_doc,
        put_home_setup_doc,
        get_email_settings_doc,
        put_email_settings_doc,
        get_email_test_doc,
        get_sentry_settings_doc,
        get_restore_doc,
        get_rules_doc,
        put_rule_doc,
        delete_rule_doc,
        run_rule_doc,
        put_rule_sources_doc,
        call_webhook_doc,
        get_watchdog_doc,
        put_watchdog_doc,
        start_restore_doc,
        stop_restore_doc,
        get_receiver_doc,
        get_device_keys_doc,
        put_device_keys_doc,
        export_device_keys_doc,
        get_exposure_doc,
        put_exposure_switch_doc,
        get_mqtt_doc,
        put_mqtt_doc,
        put_exposure_doc,
        post_reopen_matter_pairing_window_doc,
        put_sentry_settings_doc,
        post_sentry_test_doc,
        get_energy_history_doc,
        get_camera_images_doc,
        get_camera_image_doc,
        delete_camera_image_doc,
        get_notifications_doc,
        put_message_rule_doc,
        delete_message_rule_doc,
        put_sms_doc,
        create_signal_doc,
        register_push_doc,
        forget_push_doc,
        send_test_message_doc,
        get_event_stats_doc,
        get_event_deliveries_doc,
        get_unrecognized_events_doc,
        post_event_delivery_retry_doc,
        get_capability_history_doc,
        get_history_doc,
        get_heating_report_doc,
        put_preheat_doc,
        get_local_tokens_doc
    ),
    components(
        schemas(
            LoginRequestDoc,
            CameraImageDoc,
            EnergyPointDoc,
            HistoryPointDoc,
            HeatingReportDoc,
            PreheatDoc,
            MessageTriggerDoc,
            MessageDoc,
            PushDeviceDoc,
            SignalDoc,
            PushDoc,
            SmsDoc,
            NotificationsDoc,
            SmsUpdateDoc,
            PushRegistrationDoc,
            TestMessageDoc,
            ShcLoggingRequestDoc,
            RestoreDoc,
            RestoreDeviceDoc,
            RestoreScenarioDoc,
            RestoreErrorDoc,
            DeviceKeyDoc,
            DeviceKeysDoc,
            PairedDeviceDoc,
            DeviceKeysStoredDoc,
            ReceiverAnswerDoc,
            ReceiverDoc,
            ReceiverBoardDoc,
            ReceiverPacketDoc,
            ExposureListDoc,
            ExposureDeviceDoc,
            ExposurePairingDoc,
            ExposureSelectionDoc,
            ExposureSwitchDoc,
            MqttDoc,
            MqttSettingsDoc,
            MatterPairingWindowDoc,
            MessageTemplateDoc,
            MessageTemplatesDoc,
            DeviceStateEntryDoc,
            DeviceStateDoc,
            OidcConfigDoc,
            AuthModeDoc,
            ApiServerConfigDoc,
            HashDoc,
            ProductDoc,
            SunTimesDoc,
            UsbStorageDoc,
            CapabilityHistoryDoc,
            LocationDoc,
            LocalTokenDoc,
            RulesDoc,
            RuleDoc,
            RuleStateDoc,
            RuleSourcesDoc,
            RuleTriggerDoc,
            RuleActionDoc,
            WeatherValueDoc,
            WatchdogDoc,
            WatchdogSettingsDoc,
            TroubleDoc,
            TroubleKindDoc,
            EmailSettingsDoc,
            HomeSetupDoc,
            HomeSetupConfigDoc,
            EmailTestDoc,
            TelegramProviderConfigDoc,
            WebhookProviderConfigDoc,
            NotificationProviderConfigDoc,
            SentrySettingsDoc,
            SentryTestDoc,
            EventDeliveryDoc,
            UnrecognizedEventDoc,
            EventStatsDoc,
            MessageResponseDoc,
            MessagePropertiesDoc,
            MessageReadDoc
        )
    ),
    tags(
        (name = "Frontend API", description = "Documented endpoints consumed by the React UI")
    )
)]
pub struct ApiDoc;
