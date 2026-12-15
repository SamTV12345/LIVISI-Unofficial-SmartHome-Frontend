//! Everything that talks to the LIVISI Smart Home Controller (SHC).
//!
//! The SHC is an external system with its own vocabulary. This crate is the
//! anti-corruption layer: it knows the REST resources ([`api_lib`]), the
//! wire format of its realtime events ([`models::socket_event`]) and how to
//! authenticate ([`client::ShcClient`]). No other context speaks to the SHC.

pub mod api_lib;
pub mod client;
pub mod listener;
pub mod models;
pub mod shc_api;

pub use client::ShcClient;
pub use models::socket_event::SocketEvent;
pub use shc_api::ShcApi;
