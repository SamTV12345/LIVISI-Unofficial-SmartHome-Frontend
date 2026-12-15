//! Sentry mode: a core subdomain.
//!
//! Which devices are watched, when a change is worth a notification and what
//! the notification says. That is what makes the gateway more than a proxy,
//! so it lives here without any I/O: sending (Telegram, webhook) and storing
//! the settings are ports that adapters implement. Sentry never calls the
//! home; it is told what happened (see [`domain::signals`]).

pub mod application;
pub mod domain;
