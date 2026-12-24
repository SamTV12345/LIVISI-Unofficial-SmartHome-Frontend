#[cfg(test)]
mod api_tests;
mod application;
#[cfg(test)]
mod architecture_tests;
mod bridge_watch;
mod cli;
// Not wired into a send path yet (the board only receives today); the tests exercise it.
#[cfg_attr(not(test), allow(dead_code))]
mod cosip;
mod event_bus;
mod exposure;
mod ingest;
mod logging;
mod receiver;
mod restore;
mod web;
#[cfg(test)]
mod wiring_tests;

use std::process::exit;

use clap::Parser;

use crate::application::Application;
use crate::cli::Args;
use crate::logging::init_logging;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    init_logging();

    let app = match Application::build(Args::parse()).await {
        Ok(app) => app,
        Err(err) => {
            log::error!("The gateway cannot start: {}", err);
            exit(1);
        }
    };

    app.run().await
}
