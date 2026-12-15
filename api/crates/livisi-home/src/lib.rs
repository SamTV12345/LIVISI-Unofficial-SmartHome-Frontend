//! Home context: a supporting subdomain.
//!
//! It keeps the gateway's picture of the home (devices, rooms, capability
//! states, messages, interactions) and says what happened in domain terms
//! (a door opened, a battery ran low). It has no I/O: the controller, the
//! database and the event bus are ports that adapters implement.

pub mod application;
pub mod domain;
