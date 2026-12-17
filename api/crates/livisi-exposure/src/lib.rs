//! Exposure: offering devices to the outside world.
//!
//! A protocol (Matter, MQTT, ...) is an adapter. It sees devices only as
//! [`domain::ExposedDevice`] with [`domain::Ability`]s and changes them with
//! [`domain::Command`]s, so nothing here knows a protocol and a new protocol
//! needs no change here. Which devices a protocol may see is decided per
//! protocol and kept in the [`application::ExposureStore`].
//!
//! The context does not call the home. The home is reached through the
//! [`application::HomeAccess`] port, which the composition root adapts.

pub mod application;
pub mod domain;
