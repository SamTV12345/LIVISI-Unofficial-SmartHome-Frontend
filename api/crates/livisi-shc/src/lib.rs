//! Adapter to the LIVISI Smart Home Controller (SHC).
//!
//! The SHC is an external system. This crate speaks its protocol (REST in
//! [`api_lib`], the realtime socket in [`listener`], authentication in
//! [`client::ShcClient`]) and implements the home's [`Controller`] port with
//! it, so nothing else needs to know how the SHC is reached. It is the
//! anti-corruption layer: protocol quirks (the Classic generation's `[]` for
//! `null`, error bodies, token handling) end here.
//!
//! [`Controller`]: livisi_home::application::Controller

pub mod api_lib;
pub mod client;
pub mod controller;
pub mod listener;
pub mod models;
pub mod shc_api;

pub use client::ShcClient;
pub use controller::ShcController;
pub use livisi_home::domain::socket_event::SocketEvent;
pub use livisi_home::domain::unrecognized::Received;
pub use shc_api::ShcApi;
