//! The devices as HAP accessories: which services and characteristics each kind of device gets,
//! how a characteristic's current value is read from what the home last reported, and how a
//! write to a characteristic becomes a [`Command`] sent back to the home.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use livisi_exposure::domain::{Command, TARGET_MAX, TARGET_MIN};
use serde_json::{Value, json};

use crate::model::{self, Characteristic, Format, Perm, uuids};

/// What a bridged device is in HAP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Switch,
    /// A light that can only be switched.
    Lamp,
    /// A light with a brightness.
    DimmableLight,
    Contact,
    /// The heating of a room.
    Thermostat,
    Smoke,
    Motion,
}

/// What the home last told about one device, as far as HAP shows it. Temperatures are plain
/// degrees Celsius, HAP's own unit for them - no Matter-style integer scaling is needed here.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reported {
    /// Switched on (a plug, a light), open (a contact), smoke or motion detected. `None` until the home has said anything.
    pub on: Option<bool>,
    /// The brightness of a dimmable light, in percent.
    pub percent: Option<u8>,
    /// The room temperature a thermostat measures, in °C.
    pub temperature: Option<f32>,
    /// The temperature a thermostat is set to, in °C.
    pub target: Option<f32>,
}

/// What the home last told about one device, shared between the feed and the HAP connections.
#[derive(Default)]
pub struct Shared {
    reported: Mutex<Reported>,
    reachable: AtomicBool,
}

impl Shared {
    pub fn update(&self, reported: Reported, reachable: bool) {
        *self.reported.lock().unwrap_or_else(PoisonError::into_inner) = reported;
        self.reachable.store(reachable, Ordering::Release);
    }

    pub fn reported(&self) -> Reported {
        *self.reported.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn reachable(&self) -> bool {
        self.reachable.load(Ordering::Acquire)
    }
}

/// One characteristic HAP can read or write on a bridged device, independent of which accessory
/// it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    On,
    Brightness,
    ContactSensorState,
    SmokeDetected,
    MotionDetected,
    CurrentHeatingCoolingState,
    TargetHeatingCoolingState,
    CurrentTemperature,
    TargetTemperature,
    TemperatureDisplayUnits,
}

/// The `(trait, iid)` pairs the main service of each kind carries, in the order they are added
/// to the service - the accessory information service (iid 1-7) comes before all of these.
fn layout(kind: Kind) -> &'static [(Trait, u64)] {
    match kind {
        Kind::Switch | Kind::Lamp => &[(Trait::On, 9)],
        Kind::DimmableLight => &[(Trait::On, 9), (Trait::Brightness, 10)],
        Kind::Contact => &[(Trait::ContactSensorState, 9)],
        Kind::Smoke => &[(Trait::SmokeDetected, 9)],
        Kind::Motion => &[(Trait::MotionDetected, 9)],
        Kind::Thermostat => &[
            (Trait::CurrentHeatingCoolingState, 9),
            (Trait::TargetHeatingCoolingState, 10),
            (Trait::CurrentTemperature, 11),
            (Trait::TargetTemperature, 12),
            (Trait::TemperatureDisplayUnits, 13),
        ],
    }
}

/// The iid of the main service itself (the accessory information service always starts at 1 and
/// uses iids 2-7 for its own characteristics).
const MAIN_SERVICE_IID: u64 = 8;

fn main_service_type(kind: Kind) -> &'static str {
    match kind {
        Kind::Switch => uuids::service::SWITCH,
        Kind::Lamp | Kind::DimmableLight => uuids::service::LIGHTBULB,
        Kind::Contact => uuids::service::CONTACT_SENSOR,
        Kind::Thermostat => uuids::service::THERMOSTAT,
        Kind::Smoke => uuids::service::SMOKE_SENSOR,
        Kind::Motion => uuids::service::MOTION_SENSOR,
    }
}

fn model_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Switch => "Steckdose",
        Kind::Lamp => "Lampe",
        Kind::DimmableLight => "Dimmbare Lampe",
        Kind::Contact => "Kontaktsensor",
        Kind::Thermostat => "Heizkörperthermostat",
        Kind::Smoke => "Rauchmelder",
        Kind::Motion => "Bewegungsmelder",
    }
}

fn string_characteristic(iid: u64, type_: &str, value: &str) -> Characteristic {
    Characteristic::new(iid, type_, Format::String)
        .with_perms(vec![Perm::PairedRead])
        .with_value(json!(value))
}

/// `Identify` has the same iid on every accessory, the bridge included.
pub const IDENTIFY_IID: u64 = 2;

fn accessory_information(aid: u64, name: &str, kind: Kind) -> model::Service {
    model::Service::new(1, uuids::service::ACCESSORY_INFORMATION)
        .add_characteristic(
            Characteristic::new(IDENTIFY_IID, uuids::characteristic::IDENTIFY, Format::Bool)
                .with_perms(vec![Perm::PairedWrite]),
        )
        .add_characteristic(string_characteristic(
            3,
            uuids::characteristic::MANUFACTURER,
            "LIVISI (inoffiziell)",
        ))
        .add_characteristic(string_characteristic(
            4,
            uuids::characteristic::MODEL,
            model_name(kind),
        ))
        .add_characteristic(string_characteristic(5, uuids::characteristic::NAME, name))
        .add_characteristic(string_characteristic(
            6,
            uuids::characteristic::SERIAL_NUMBER,
            &format!("livisi-{aid}"),
        ))
        .add_characteristic(string_characteristic(
            7,
            uuids::characteristic::FIRMWARE_REVISION,
            "1.0.0",
        ))
}

/// The current value of one characteristic, as HAP's JSON wants it.
pub(crate) fn read_value(trait_: Trait, reported: &Reported) -> Value {
    match trait_ {
        Trait::On => json!(reported.on.unwrap_or(false)),
        Trait::Brightness => json!(reported.percent.unwrap_or(0)),
        // HAP's Contact Sensor State: 0 = contact detected (closed), 1 = not detected (open).
        Trait::ContactSensorState => json!(u8::from(reported.on == Some(true))),
        // A number in HAP, too: 1 = smoke.
        Trait::SmokeDetected => json!(u8::from(reported.on == Some(true))),
        Trait::MotionDetected => json!(reported.on == Some(true)),
        // The gateway only offers heating, so "current state" is Heat whenever we are below the
        // target and Off otherwise, and "target state" is always Heat (1): there is no cooling
        // and no schedule to represent Auto.
        Trait::CurrentHeatingCoolingState => {
            let heating = match (reported.temperature, reported.target) {
                (Some(current), Some(target)) => current < target,
                _ => false,
            };
            json!(u8::from(heating))
        }
        Trait::TargetHeatingCoolingState => json!(1u8),
        Trait::CurrentTemperature => json!(reported.temperature.unwrap_or(0.0)),
        Trait::TargetTemperature => json!(reported.target.unwrap_or(TARGET_MIN)),
        Trait::TemperatureDisplayUnits => json!(0u8), // Celsius
    }
}

fn characteristic_for(trait_: Trait, iid: u64, reported: &Reported) -> Characteristic {
    let value = read_value(trait_, reported);
    match trait_ {
        Trait::On => Characteristic::new(iid, uuids::characteristic::ON, Format::Bool)
            .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
            .with_value(value),
        Trait::Brightness => {
            Characteristic::new(iid, uuids::characteristic::BRIGHTNESS, Format::Uint8)
                .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
                .with_unit("percentage")
                .with_min_value(0.0)
                .with_max_value(100.0)
                .with_min_step(1.0)
                .with_value(value)
        }
        Trait::ContactSensorState => Characteristic::new(
            iid,
            uuids::characteristic::CONTACT_SENSOR_STATE,
            Format::Uint8,
        )
        .with_perms(vec![Perm::PairedRead, Perm::Notify])
        .with_min_value(0.0)
        .with_max_value(1.0)
        .with_min_step(1.0)
        .with_value(value),
        Trait::SmokeDetected => {
            Characteristic::new(iid, uuids::characteristic::SMOKE_DETECTED, Format::Uint8)
                .with_perms(vec![Perm::PairedRead, Perm::Notify])
                .with_min_value(0.0)
                .with_max_value(1.0)
                .with_min_step(1.0)
                .with_value(value)
        }
        Trait::MotionDetected => {
            Characteristic::new(iid, uuids::characteristic::MOTION_DETECTED, Format::Bool)
                .with_perms(vec![Perm::PairedRead, Perm::Notify])
                .with_value(value)
        }
        Trait::CurrentHeatingCoolingState => Characteristic::new(
            iid,
            uuids::characteristic::CURRENT_HEATING_COOLING_STATE,
            Format::Uint8,
        )
        .with_perms(vec![Perm::PairedRead, Perm::Notify])
        .with_min_value(0.0)
        .with_max_value(2.0)
        .with_min_step(1.0)
        .with_value(value),
        Trait::TargetHeatingCoolingState => Characteristic::new(
            iid,
            uuids::characteristic::TARGET_HEATING_COOLING_STATE,
            Format::Uint8,
        )
        .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
        .with_min_value(0.0)
        // Off and Heat; Apple Home then does not offer Cool (2) and Auto (3).
        .with_max_value(1.0)
        .with_min_step(1.0)
        .with_value(value),
        Trait::CurrentTemperature => Characteristic::new(
            iid,
            uuids::characteristic::CURRENT_TEMPERATURE,
            Format::Float,
        )
        .with_perms(vec![Perm::PairedRead, Perm::Notify])
        .with_unit("celsius")
        .with_min_value(0.0)
        .with_max_value(100.0)
        .with_min_step(0.1)
        .with_value(value),
        Trait::TargetTemperature => Characteristic::new(
            iid,
            uuids::characteristic::TARGET_TEMPERATURE,
            Format::Float,
        )
        .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
        .with_unit("celsius")
        .with_min_value(f64::from(TARGET_MIN))
        .with_max_value(f64::from(TARGET_MAX))
        .with_min_step(0.5)
        .with_value(value),
        Trait::TemperatureDisplayUnits => Characteristic::new(
            iid,
            uuids::characteristic::TEMPERATURE_DISPLAY_UNITS,
            Format::Uint8,
        )
        .with_perms(vec![Perm::PairedRead, Perm::PairedWrite, Perm::Notify])
        .with_min_value(0.0)
        .with_max_value(1.0)
        .with_min_step(1.0)
        .with_value(value),
    }
}

/// Builds the full HAP accessory for one bridged device: the accessory information service every
/// accessory carries, plus the one service that fits its kind.
pub fn build_accessory(aid: u64, name: &str, kind: Kind, reported: &Reported) -> model::Accessory {
    let mut main =
        model::Service::new(MAIN_SERVICE_IID, main_service_type(kind)).with_primary(true);
    for &(trait_, iid) in layout(kind) {
        main = main.add_characteristic(characteristic_for(trait_, iid, reported));
    }
    model::Accessory::new(aid)
        .add_service(accessory_information(aid, name, kind))
        .add_service(main)
}

/// Builds the bridge's own accessory (`aid` 1): just the accessory information service, like a
/// real HAP bridge's main accessory - the devices themselves are the ones with a main service.
pub fn build_bridge_accessory(aid: u64, name: &str) -> model::Accessory {
    model::Accessory::new(aid).add_service(
        model::Service::new(1, uuids::service::ACCESSORY_INFORMATION)
            .add_characteristic(
                Characteristic::new(IDENTIFY_IID, uuids::characteristic::IDENTIFY, Format::Bool)
                    .with_perms(vec![Perm::PairedWrite]),
            )
            .add_characteristic(string_characteristic(
                3,
                uuids::characteristic::MANUFACTURER,
                "LIVISI (inoffiziell)",
            ))
            .add_characteristic(string_characteristic(
                4,
                uuids::characteristic::MODEL,
                "LIVISI Bridge",
            ))
            .add_characteristic(string_characteristic(5, uuids::characteristic::NAME, name))
            .add_characteristic(string_characteristic(
                6,
                uuids::characteristic::SERIAL_NUMBER,
                "livisi-bridge",
            ))
            .add_characteristic(string_characteristic(
                7,
                uuids::characteristic::FIRMWARE_REVISION,
                "1.0.0",
            )),
    )
}

/// The [`Trait`] a given iid of a given kind's accessory is, if any (iids 1-7 are the accessory
/// information service, which nothing here reads or writes beyond what [`build_accessory`] fixed
/// once).
pub fn trait_at(kind: Kind, iid: u64) -> Option<Trait> {
    layout(kind)
        .iter()
        .find(|&&(_, candidate)| candidate == iid)
        .map(|&(trait_, _)| trait_)
}

/// A yes or no as controllers send it: JSON booleans, but also the numbers 1 and 0.
pub fn as_bool(value: &Value) -> Option<bool> {
    value.as_bool().or(match value.as_u64() {
        Some(0) => Some(false),
        Some(1) => Some(true),
        _ => None,
    })
}

/// Why a write is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    ReadOnly,
    InvalidValue,
}

/// What [`Command`] a written value turns into; `None` when the value is fine but there is
/// nothing to do for it.
pub fn command_for_write(
    kind: Kind,
    trait_: Trait,
    value: &Value,
) -> Result<Option<Command>, WriteError> {
    let command = match trait_ {
        Trait::On => as_bool(value).and_then(|on| match kind {
            Kind::Switch => Some(Command::SetSwitch(on)),
            Kind::Lamp | Kind::DimmableLight => Some(Command::SetLight(on)),
            Kind::Contact | Kind::Thermostat | Kind::Smoke | Kind::Motion => None,
        }),
        Trait::Brightness => value
            .as_u64()
            .and_then(|percent| u8::try_from(percent).ok())
            .and_then(|percent| Command::set_brightness(percent).ok()),
        Trait::TargetTemperature => value
            .as_f64()
            .and_then(|celsius| Command::set_target(celsius as f32).ok()),
        // Turning the thermostat "Off" from the Home app is the only state change we can carry
        // out without a temperature in the same write. Heat is what the thermostat always does;
        // the next TargetTemperature write (if any) is what actually sets the room. Cool and
        // Auto do not exist here.
        Trait::TargetHeatingCoolingState => match value.as_u64() {
            Some(0) => Command::set_target(TARGET_MIN).ok(),
            Some(1) => return Ok(None),
            _ => None,
        },
        // Only what a controller shows the temperature in; it makes no difference to the home.
        Trait::TemperatureDisplayUnits => match value.as_u64() {
            Some(0 | 1) => return Ok(None),
            _ => None,
        },
        Trait::ContactSensorState
        | Trait::SmokeDetected
        | Trait::MotionDetected
        | Trait::CurrentHeatingCoolingState
        | Trait::CurrentTemperature => return Err(WriteError::ReadOnly),
    };
    command.map(Some).ok_or(WriteError::InvalidValue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_home_reports_is_what_is_read_back() {
        let shared = Shared::default();
        assert_eq!(shared.reported(), Reported::default());
        let reported = Reported {
            on: Some(true),
            percent: Some(40),
            ..Default::default()
        };
        shared.update(reported, false);
        assert_eq!(shared.reported(), reported);
        assert!(!shared.reachable());
    }

    #[test]
    fn every_kind_gets_the_accessory_information_service_and_its_own_main_service() {
        for kind in [
            Kind::Switch,
            Kind::Lamp,
            Kind::DimmableLight,
            Kind::Contact,
            Kind::Thermostat,
            Kind::Smoke,
            Kind::Motion,
        ] {
            let accessory = build_accessory(5, "Testgerät", kind, &Reported::default());
            assert_eq!(accessory.aid, 5);
            assert_eq!(accessory.services.len(), 2);
            assert_eq!(accessory.services[0].iid, 1);
            assert_eq!(
                accessory.services[0].type_,
                uuids::service::ACCESSORY_INFORMATION
            );
            assert_eq!(accessory.services[0].characteristics.len(), 6);
            assert_eq!(accessory.services[1].iid, MAIN_SERVICE_IID);
            assert_eq!(accessory.services[1].type_, main_service_type(kind));
            assert_eq!(
                accessory.services[1].characteristics.len(),
                layout(kind).len()
            );
        }
    }

    #[test]
    fn trait_at_matches_the_layout_in_both_directions() {
        for kind in [
            Kind::Switch,
            Kind::DimmableLight,
            Kind::Contact,
            Kind::Thermostat,
            Kind::Smoke,
            Kind::Motion,
        ] {
            for &(trait_, iid) in layout(kind) {
                assert_eq!(trait_at(kind, iid), Some(trait_));
            }
            assert_eq!(
                trait_at(kind, 1),
                None,
                "the accessory information service is not a trait"
            );
        }
    }

    #[test]
    fn a_switch_and_a_lamp_read_on_off_and_a_dimmable_light_also_reads_brightness() {
        let reported = Reported {
            on: Some(true),
            percent: Some(42),
            ..Default::default()
        };
        assert_eq!(read_value(Trait::On, &reported), json!(true));
        assert_eq!(read_value(Trait::Brightness, &reported), json!(42));
    }

    #[test]
    fn a_contact_reads_open_as_1_and_closed_as_0() {
        let open = Reported {
            on: Some(true),
            ..Default::default()
        };
        let closed = Reported {
            on: Some(false),
            ..Default::default()
        };
        assert_eq!(read_value(Trait::ContactSensorState, &open), json!(1));
        assert_eq!(read_value(Trait::ContactSensorState, &closed), json!(0));
    }

    #[test]
    fn smoke_reads_as_a_number_and_motion_as_a_boolean() {
        let reported = |on| Reported {
            on,
            ..Default::default()
        };
        for (on, smoke, motion) in [
            (Some(true), 1, true),
            (Some(false), 0, false),
            (None, 0, false),
        ] {
            assert_eq!(
                read_value(Trait::SmokeDetected, &reported(on)),
                json!(smoke)
            );
            assert_eq!(
                read_value(Trait::MotionDetected, &reported(on)),
                json!(motion)
            );
        }
    }

    #[test]
    fn a_thermostat_reads_heating_only_while_below_its_target() {
        let below = Reported {
            temperature: Some(19.0),
            target: Some(21.0),
            ..Default::default()
        };
        let above = Reported {
            temperature: Some(23.0),
            target: Some(21.0),
            ..Default::default()
        };
        assert_eq!(
            read_value(Trait::CurrentHeatingCoolingState, &below),
            json!(1)
        );
        assert_eq!(
            read_value(Trait::CurrentHeatingCoolingState, &above),
            json!(0)
        );
        assert_eq!(read_value(Trait::CurrentTemperature, &below), json!(19.0));
        assert_eq!(read_value(Trait::TargetTemperature, &below), json!(21.0));
    }

    #[test]
    fn writing_on_sends_the_right_command_for_the_kind() {
        assert_eq!(
            command_for_write(Kind::Switch, Trait::On, &json!(true)),
            Ok(Some(Command::SetSwitch(true)))
        );
        // Some controllers send a boolean as a number.
        assert_eq!(
            command_for_write(Kind::Switch, Trait::On, &json!(0)),
            Ok(Some(Command::SetSwitch(false)))
        );
        assert_eq!(
            command_for_write(Kind::Switch, Trait::On, &json!(2)),
            Err(WriteError::InvalidValue)
        );
        assert_eq!(
            command_for_write(Kind::Lamp, Trait::On, &json!(false)),
            Ok(Some(Command::SetLight(false)))
        );
        assert_eq!(
            command_for_write(Kind::DimmableLight, Trait::On, &json!(true)),
            Ok(Some(Command::SetLight(true)))
        );
    }

    #[test]
    fn writing_brightness_and_target_temperature_sends_the_matching_command() {
        assert_eq!(
            command_for_write(Kind::DimmableLight, Trait::Brightness, &json!(55)),
            Ok(Some(Command::SetBrightness(55)))
        );
        assert_eq!(
            command_for_write(Kind::Thermostat, Trait::TargetTemperature, &json!(21.5)),
            Ok(Some(Command::SetTarget(21.5)))
        );
    }

    #[test]
    fn turning_the_thermostat_off_targets_the_lowest_temperature_and_on_does_nothing_on_its_own() {
        assert_eq!(
            command_for_write(
                Kind::Thermostat,
                Trait::TargetHeatingCoolingState,
                &json!(0)
            ),
            Ok(Some(Command::SetTarget(TARGET_MIN)))
        );
        assert_eq!(
            command_for_write(
                Kind::Thermostat,
                Trait::TargetHeatingCoolingState,
                &json!(1)
            ),
            Ok(None)
        );
        assert_eq!(
            command_for_write(
                Kind::Thermostat,
                Trait::TargetHeatingCoolingState,
                &json!(3)
            ),
            Err(WriteError::InvalidValue)
        );
    }

    #[test]
    fn read_only_traits_never_produce_a_command() {
        assert_eq!(
            command_for_write(Kind::Contact, Trait::ContactSensorState, &json!(1)),
            Err(WriteError::ReadOnly)
        );
        assert_eq!(
            command_for_write(Kind::Thermostat, Trait::CurrentTemperature, &json!(21.0)),
            Err(WriteError::ReadOnly)
        );
        for (kind, trait_) in [
            (Kind::Smoke, Trait::SmokeDetected),
            (Kind::Motion, Trait::MotionDetected),
        ] {
            assert_eq!(
                command_for_write(kind, trait_, &json!(0)),
                Err(WriteError::ReadOnly)
            );
        }
    }
}
