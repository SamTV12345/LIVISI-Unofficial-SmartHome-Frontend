//! Notices when something that should work does not: the controller does not answer, a device
//! cannot be reached, a room does not get warm. It says so once, and once more when it is over.

mod application;
mod domain;

pub use application::{House, Kept, Messenger, WatchdogService, WatchdogStore};
pub use domain::{Climate, Device, Kind, Observation, Settings, Trouble};
