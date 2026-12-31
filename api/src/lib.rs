//! The gateway as a library, so a separate binary can start it with an SHC inclusion codec
//! injected (see [`run`] and [`shc_crypto`]). The public binary ([`main`](../bin/)) starts it
//! without one.

#[cfg(test)]
mod api_tests;
mod application;
#[cfg(test)]
mod architecture_tests;
mod bridge_watch;
mod cli;
mod energy;
mod event_bus;
mod exposure;
mod heating;
mod history;
mod ingest;
mod logging;
mod preheat;
mod receiver;
mod restore;
mod rules;
mod scenario_messages;
pub mod shc_crypto;
mod standalone;
mod standalone_controller;
pub use livisi_shc_mode::{protocol as shc_protocol, store as shc_store};
mod watchdog;
mod web;
#[cfg(test)]
mod wiring_tests;

use std::sync::Arc;

use clap::Parser;

use crate::application::Application;
use crate::cli::Args;
use crate::logging::init_logging;
use crate::shc_crypto::NetworkKeyCodec;
use crate::shc_protocol::DeviceProtocol;

/// Start the gateway.
///
/// `codec` is the SHC inclusion crypto; `protocol` is the engine that reads the
/// devices' radio packets. The public build passes `None` for both and runs without
/// SHC mode; a build that has the (non-public) implementations passes `Some(..)`.
/// The codec's gateway→antenna send path does not exist yet, so for now its mere
/// presence is only reported; the protocol, when present, is fed every packet the
/// receiver hears.
pub async fn run(
    codec: Option<Arc<dyn NetworkKeyCodec>>,
    protocol: Option<Arc<dyn DeviceProtocol>>,
) -> std::io::Result<()> {
    init_logging();

    if codec.is_some() {
        log::info!("SHC inclusion codec present; SHC mode available.");
    } else {
        log::info!("SHC inclusion codec not present; this build cannot act as an SHC.");
    }

    let app = match Application::build(Args::parse(), protocol).await {
        Ok(app) => app,
        Err(err) => {
            log::error!("The gateway cannot start: {}", err);
            std::process::exit(1);
        }
    };

    app.run().await
}
