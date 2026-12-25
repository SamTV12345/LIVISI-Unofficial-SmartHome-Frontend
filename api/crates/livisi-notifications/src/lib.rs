//! Notifications: a message to the phone when something changes in the home.
//!
//! The scenarios of the original app sent push messages and SMS through a cloud that no longer
//! exists. Here the gateway sends them itself. It looks at what the controller reports, so a
//! message can hang on every sensor and on every state of the user's own, which a scenario sets.

pub mod application;
pub mod domain;
