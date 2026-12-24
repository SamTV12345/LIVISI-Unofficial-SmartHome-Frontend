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
mod event_bus;
mod exposure;
mod ingest;
mod logging;
mod receiver;
mod restore;
pub mod shc_crypto;
mod web;
#[cfg(test)]
mod wiring_tests;

use std::sync::Arc;

use clap::Parser;

use crate::application::Application;
use crate::cli::Args;
use crate::logging::init_logging;
use crate::shc_crypto::NetworkKeyCodec;

/// Start the gateway.
///
/// `codec` is the SHC inclusion implementation. The public build passes `None` and runs
/// without SHC inclusion; a build that has the (non-public) codec passes `Some(..)`.
/// The gateway→antenna send path that will consume the codec does not exist yet, so for now
/// this only reports whether the codec is present.
pub async fn run(codec: Option<Arc<dyn NetworkKeyCodec>>) -> std::io::Result<()> {
    init_logging();

    if codec.is_some() {
        log::info!("SHC inclusion codec present; SHC mode available.");
    } else {
        log::info!("SHC inclusion codec not present; this build cannot act as an SHC.");
    }

    let app = match Application::build(Args::parse()).await {
        Ok(app) => app,
        Err(err) => {
            log::error!("The gateway cannot start: {}", err);
            std::process::exit(1);
        }
    };

    app.run().await
}
