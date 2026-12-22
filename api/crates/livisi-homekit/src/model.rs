//! The HAP "accessory database": the data model behind the `GET /accessories` response every HAP
//! accessory server returns to a paired controller, describing every accessory, its services and
//! characteristics. Field names and casing are cross-checked against `homebridge/HAP-NodeJS`
//! (`src/lib/Characteristic.ts`, `src/lib/Service.ts`, `src/lib/Accessory.ts`), the most complete
//! maintained HAP implementation, since a wrong field name or UUID makes a real controller
//! silently ignore the accessory.

use serde::{Deserialize, Serialize};

/// Top-level body of the `GET /accessories` response: HAP wraps the array of accessories in an
/// object with a single `"accessories"` key rather than returning a bare JSON array.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccessoriesResponse {
    pub accessories: Vec<Accessory>,
}

impl AccessoriesResponse {
    pub fn new(accessories: Vec<Accessory>) -> Self {
        Self { accessories }
    }
}

/// One accessory: a bridge itself, or one bridged device. `aid` is the accessory instance id,
/// unique within this accessory server (the bridge's own accessory always uses `aid` 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accessory {
    pub aid: u64,
    pub services: Vec<Service>,
}

impl Accessory {
    pub fn new(aid: u64) -> Self {
        Self {
            aid,
            services: Vec::new(),
        }
    }

    pub fn add_service(mut self, service: Service) -> Self {
        self.services.push(service);
        self
    }
}

/// One service of an accessory (e.g. a Lightbulb or AccessoryInformation service).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Service {
    pub iid: u64,
    #[serde(rename = "type")]
    pub type_: String,
    pub characteristics: Vec<Characteristic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linked: Option<Vec<u64>>,
}

impl Service {
    pub fn new(iid: u64, type_: impl Into<String>) -> Self {
        Self {
            iid,
            type_: type_.into(),
            characteristics: Vec::new(),
            primary: None,
            hidden: None,
            linked: None,
        }
    }

    pub fn add_characteristic(mut self, characteristic: Characteristic) -> Self {
        self.characteristics.push(characteristic);
        self
    }

    pub fn with_primary(mut self, primary: bool) -> Self {
        self.primary = Some(primary);
        self
    }

    pub fn with_hidden(mut self, hidden: bool) -> Self {
        self.hidden = Some(hidden);
        self
    }

    pub fn with_linked(mut self, linked: Vec<u64>) -> Self {
        self.linked = Some(linked);
        self
    }
}

/// One characteristic of a service: a single readable/writable/notifiable value such as `On` or
/// `Brightness`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Characteristic {
    pub iid: u64,
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<serde_json::Value>,
    pub perms: Vec<Perm>,
    pub format: Format,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(rename = "minValue", skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(rename = "maxValue", skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(rename = "minStep", skip_serializing_if = "Option::is_none")]
    pub min_step: Option<f64>,
    #[serde(rename = "maxLen", skip_serializing_if = "Option::is_none")]
    pub max_len: Option<u32>,
    #[serde(rename = "maxDataLen", skip_serializing_if = "Option::is_none")]
    pub max_data_len: Option<u32>,
}

impl Characteristic {
    pub fn new(iid: u64, type_: impl Into<String>, format: Format) -> Self {
        Self {
            iid,
            type_: type_.into(),
            value: None,
            perms: Vec::new(),
            format,
            description: None,
            unit: None,
            min_value: None,
            max_value: None,
            min_step: None,
            max_len: None,
            max_data_len: None,
        }
    }

    pub fn with_perms(mut self, perms: Vec<Perm>) -> Self {
        self.perms = perms;
        self
    }

    pub fn with_value(mut self, value: serde_json::Value) -> Self {
        self.value = Some(value);
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn with_unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn with_min_value(mut self, min_value: f64) -> Self {
        self.min_value = Some(min_value);
        self
    }

    pub fn with_max_value(mut self, max_value: f64) -> Self {
        self.max_value = Some(max_value);
        self
    }

    pub fn with_min_step(mut self, min_step: f64) -> Self {
        self.min_step = Some(min_step);
        self
    }

    pub fn with_max_len(mut self, max_len: u32) -> Self {
        self.max_len = Some(max_len);
        self
    }

    pub fn with_max_data_len(mut self, max_data_len: u32) -> Self {
        self.max_data_len = Some(max_data_len);
        self
    }
}

/// A characteristic's permission, HAP's exact two-letter wire string per variant (confirmed
/// against HAP-NodeJS's `Perms` enum in `Characteristic.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perm {
    #[serde(rename = "pr")]
    PairedRead,
    #[serde(rename = "pw")]
    PairedWrite,
    #[serde(rename = "ev")]
    Notify,
    #[serde(rename = "aa")]
    AdditionalAuthorization,
    #[serde(rename = "tw")]
    TimedWrite,
    #[serde(rename = "hd")]
    Hidden,
    #[serde(rename = "wr")]
    WriteResponse,
}

/// A characteristic's value format, HAP's exact lowercase wire string per variant (confirmed
/// against HAP-NodeJS's `Formats` enum in `Characteristic.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[serde(rename = "bool")]
    Bool,
    #[serde(rename = "uint8")]
    Uint8,
    #[serde(rename = "uint16")]
    Uint16,
    #[serde(rename = "uint32")]
    Uint32,
    #[serde(rename = "uint64")]
    Uint64,
    #[serde(rename = "int")]
    Int,
    #[serde(rename = "float")]
    Float,
    #[serde(rename = "string")]
    String,
    #[serde(rename = "tlv8")]
    Tlv8,
    #[serde(rename = "data")]
    Data,
}

/// Well-known service and characteristic UUIDs, in HAP's full long form
/// (`0000XXXX-0000-1000-8000-0026BB765291`). Each short code is confirmed against HAP-NodeJS's
/// `src/lib/definitions/ServiceDefinitions.ts` and `src/lib/definitions/CharacteristicDefinitions.ts`.
pub mod uuids {
    /// Service UUIDs.
    pub mod service {
        pub const ACCESSORY_INFORMATION: &str = "0000003E-0000-1000-8000-0026BB765291";
        pub const SWITCH: &str = "00000049-0000-1000-8000-0026BB765291";
        pub const LIGHTBULB: &str = "00000043-0000-1000-8000-0026BB765291";
        pub const CONTACT_SENSOR: &str = "00000080-0000-1000-8000-0026BB765291";
        pub const SMOKE_SENSOR: &str = "00000087-0000-1000-8000-0026BB765291";
        pub const MOTION_SENSOR: &str = "00000085-0000-1000-8000-0026BB765291";
        pub const THERMOSTAT: &str = "0000004A-0000-1000-8000-0026BB765291";
    }

    /// Characteristic UUIDs.
    pub mod characteristic {
        pub const IDENTIFY: &str = "00000014-0000-1000-8000-0026BB765291";
        pub const MANUFACTURER: &str = "00000020-0000-1000-8000-0026BB765291";
        pub const MODEL: &str = "00000021-0000-1000-8000-0026BB765291";
        pub const NAME: &str = "00000023-0000-1000-8000-0026BB765291";
        pub const SERIAL_NUMBER: &str = "00000030-0000-1000-8000-0026BB765291";
        pub const FIRMWARE_REVISION: &str = "00000052-0000-1000-8000-0026BB765291";
        pub const ON: &str = "00000025-0000-1000-8000-0026BB765291";
        pub const BRIGHTNESS: &str = "00000008-0000-1000-8000-0026BB765291";
        pub const CONTACT_SENSOR_STATE: &str = "0000006A-0000-1000-8000-0026BB765291";
        pub const SMOKE_DETECTED: &str = "00000076-0000-1000-8000-0026BB765291";
        pub const MOTION_DETECTED: &str = "00000022-0000-1000-8000-0026BB765291";
        pub const CURRENT_TEMPERATURE: &str = "00000011-0000-1000-8000-0026BB765291";
        pub const TARGET_TEMPERATURE: &str = "00000035-0000-1000-8000-0026BB765291";
        pub const CURRENT_HEATING_COOLING_STATE: &str = "0000000F-0000-1000-8000-0026BB765291";
        pub const TARGET_HEATING_COOLING_STATE: &str = "00000033-0000-1000-8000-0026BB765291";
        pub const TEMPERATURE_DISPLAY_UNITS: &str = "00000036-0000-1000-8000-0026BB765291";
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::uuids::characteristic as ctype;
    use super::uuids::service as stype;
    use super::*;

    fn lightbulb_service() -> Service {
        Service::new(2, stype::LIGHTBULB)
            .with_primary(true)
            .add_characteristic(
                Characteristic::new(3, ctype::ON, Format::Bool)
                    .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
                    .with_description("On")
                    .with_value(json!(false)),
            )
            .add_characteristic(
                Characteristic::new(4, ctype::BRIGHTNESS, Format::Uint8)
                    .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
                    .with_description("Brightness")
                    .with_value(json!(100))
                    .with_unit("percentage")
                    .with_min_value(0.0)
                    .with_max_value(100.0)
                    .with_min_step(1.0),
            )
    }

    fn accessory_information_service() -> Service {
        Service::new(1, stype::ACCESSORY_INFORMATION)
            .add_characteristic(
                Characteristic::new(5, ctype::IDENTIFY, Format::Bool)
                    .with_perms(vec![Perm::PairedWrite])
                    .with_description("Identify"),
            )
            .add_characteristic(
                Characteristic::new(6, ctype::MANUFACTURER, Format::String)
                    .with_perms(vec![Perm::PairedRead])
                    .with_description("Manufacturer")
                    .with_value(json!("LIVISI")),
            )
            .add_characteristic(
                Characteristic::new(7, ctype::NAME, Format::String)
                    .with_perms(vec![Perm::PairedRead])
                    .with_description("Name")
                    .with_value(json!("Living Room Light")),
            )
    }

    #[test]
    fn perm_serializes_to_hap_wire_strings() {
        let perms = vec![
            Perm::PairedRead,
            Perm::PairedWrite,
            Perm::Notify,
            Perm::AdditionalAuthorization,
            Perm::TimedWrite,
            Perm::Hidden,
            Perm::WriteResponse,
        ];
        let value = serde_json::to_value(&perms).expect("vec of enum always serializes");
        assert_eq!(value, json!(["pr", "pw", "ev", "aa", "tw", "hd", "wr"]));
    }

    #[test]
    fn format_serializes_to_hap_wire_strings() {
        let formats = vec![
            Format::Bool,
            Format::Uint8,
            Format::Uint16,
            Format::Uint32,
            Format::Uint64,
            Format::Int,
            Format::Float,
            Format::String,
            Format::Tlv8,
            Format::Data,
        ];
        let value = serde_json::to_value(&formats).expect("vec of enum always serializes");
        assert_eq!(
            value,
            json!([
                "bool", "uint8", "uint16", "uint32", "uint64", "int", "float", "string", "tlv8",
                "data"
            ])
        );
    }

    #[test]
    fn characteristic_serializes_type_key_and_omits_unset_optionals() {
        let characteristic = Characteristic::new(3, ctype::ON, Format::Bool)
            .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
            .with_value(json!(true));
        let value =
            serde_json::to_value(&characteristic).expect("characteristic always serializes");

        assert_eq!(value["iid"], json!(3));
        assert_eq!(value["type"], json!(ctype::ON));
        assert_eq!(value["value"], json!(true));
        assert_eq!(value["perms"], json!(["pr", "pw", "ev"]));
        assert_eq!(value["format"], json!("bool"));
        assert!(
            value.get("description").is_none(),
            "unset description must not appear"
        );
        assert!(value.get("unit").is_none(), "unset unit must not appear");
        assert!(
            value.get("minValue").is_none(),
            "unset minValue must not appear"
        );
    }

    #[test]
    fn characteristic_serializes_numeric_bounds_with_camel_case_keys() {
        let characteristic = Characteristic::new(4, ctype::BRIGHTNESS, Format::Uint8)
            .with_perms(vec![Perm::PairedRead, Perm::PairedWrite])
            .with_min_value(0.0)
            .with_max_value(100.0)
            .with_min_step(1.0);
        let value =
            serde_json::to_value(&characteristic).expect("characteristic always serializes");

        assert_eq!(value["minValue"], json!(0.0));
        assert_eq!(value["maxValue"], json!(100.0));
        assert_eq!(value["minStep"], json!(1.0));
    }

    #[test]
    fn service_serializes_type_key_and_characteristics() {
        let service = lightbulb_service();
        let value = serde_json::to_value(&service).expect("service always serializes");

        assert_eq!(value["iid"], json!(2));
        assert_eq!(value["type"], json!(stype::LIGHTBULB));
        assert_eq!(value["primary"], json!(true));
        assert!(
            value.get("hidden").is_none(),
            "unset hidden must not appear"
        );
        assert!(
            value.get("linked").is_none(),
            "unset linked must not appear"
        );
        assert_eq!(value["characteristics"].as_array().expect("array").len(), 2);
    }

    #[test]
    fn accessories_response_wraps_accessories_in_an_object() {
        let accessory = Accessory::new(2)
            .add_service(accessory_information_service())
            .add_service(lightbulb_service());
        let response = AccessoriesResponse::new(vec![accessory]);

        let value = serde_json::to_value(&response).expect("response always serializes");
        assert!(
            value.is_object(),
            "HAP wraps the array in an object, not a bare array"
        );
        assert_eq!(value["accessories"].as_array().expect("array").len(), 1);
        assert_eq!(value["accessories"][0]["aid"], json!(2));
        assert_eq!(
            value["accessories"][0]["services"]
                .as_array()
                .expect("array")
                .len(),
            2
        );

        let lightbulb = &value["accessories"][0]["services"][1];
        assert_eq!(lightbulb["type"], json!(stype::LIGHTBULB));
        let on_characteristic = &lightbulb["characteristics"][0];
        assert_eq!(on_characteristic["type"], json!(ctype::ON));
        assert_eq!(on_characteristic["value"], json!(false));
    }

    #[test]
    fn well_known_uuids_use_hap_long_form() {
        assert_eq!(stype::LIGHTBULB, "00000043-0000-1000-8000-0026BB765291");
        assert_eq!(
            stype::ACCESSORY_INFORMATION,
            "0000003E-0000-1000-8000-0026BB765291"
        );
        assert_eq!(ctype::ON, "00000025-0000-1000-8000-0026BB765291");
        assert_eq!(
            ctype::CURRENT_HEATING_COOLING_STATE,
            "0000000F-0000-1000-8000-0026BB765291"
        );
    }
}
