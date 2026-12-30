//! Use cases of the home and the ports they need.

pub mod ports;
pub mod service;
pub mod state;

pub use ports::{Controller, ControllerError, ControllerResult, FailureKind, HomeEvents};
pub use service::{HomeService, SunTimesError};
pub use state::HomeState;
