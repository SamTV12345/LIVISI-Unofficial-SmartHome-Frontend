//! The home in the words of the SHC's vocabulary (devices, capabilities,
//! locations, messages, interactions) and what the home does with the
//! changes it is told about. Pure: no I/O, no frameworks.

pub mod action;
pub mod capability;
pub mod device;
pub mod email;
pub mod energy;
pub mod events;
pub mod hash;
pub mod home;
pub mod home_setup;
pub mod image;
pub mod interaction;
pub mod livisi_response_type;
pub mod local_token;
pub mod location;
pub mod message;
pub mod relationship;
pub mod socket_event;
pub mod status;
pub mod sun;
pub mod unmount_service;
pub mod unrecognized;
pub mod user;
pub mod user_storage;

pub use events::{BatteryLow, ConfigRefreshed, ContactChanged, HomeEvent, SmokeAlarmRaised};
pub use home::{CapabilitiesStore, DeviceStore, Home};
