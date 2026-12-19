//! Restore: a supporting subdomain.
//!
//! A new or emptied controller gets its devices back from a saved configuration: the person resets
//! each device, the controller finds it, and the gateway gives it its old name in its old room. The
//! saved configuration, the controller and the controller's search are ports ([`Blueprints`],
//! [`TargetHome`], [`Discovery`]). The device keys cannot be restored this way; the controller needs
//! them beforehand.

pub mod domain;
mod service;

pub use service::{
    Blueprints, Discovery, Found, Progress, RestoreError, RestoreService, TargetHome,
};
