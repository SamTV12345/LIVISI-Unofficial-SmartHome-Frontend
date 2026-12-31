//! The dependency rule of the hexagon, checked on the crates' manifests:
//! domain and application code (the contexts) never depend on a framework,
//! on I/O, on an adapter or on another context; adapters point inwards.

use std::collections::BTreeSet;
use std::path::Path;

/// The crates that hold a context's domain and application code.
const CONTEXTS: [&str; 11] = [
    "livisi-home",
    "livisi-history",
    "livisi-sentry",
    "livisi-watchdog",
    "livisi-rules",
    "livisi-preheat",
    "livisi-notifications",
    "livisi-snapshots",
    "livisi-restore",
    "livisi-exposure",
    "livisi-shc-mode",
];
/// Adapters: they implement a context's ports against a technology.
const ADAPTERS: [&str; 8] = [
    "livisi-shc",
    "livisi-postgres",
    "livisi-notifiers",
    "livisi-shc-mock",
    "livisi-matter",
    "livisi-homekit",
    "livisi-mqtt",
    "livisi-outside",
];
/// Anything that performs I/O or brings a web/database framework.
const TECHNOLOGY: [&str; 12] = [
    "reqwest",
    "tokio-postgres",
    "postgres",
    "sqlx",
    "axum",
    "hyper",
    "tungstenite",
    "tokio-tungstenite",
    "deadpool-postgres",
    "livisi-infrastructure",
    "livisi-events",
    "tokio",
];

fn dependencies(krate: &str) -> BTreeSet<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("crates")
        .join(krate)
        .join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest)
        .unwrap_or_else(|e| panic!("{}: {e}", manifest.display()));
    let value: toml::Table = text.parse().unwrap();
    value
        .get("dependencies")
        .and_then(|d| d.as_table())
        .map(|d| d.keys().cloned().collect())
        .unwrap_or_default()
}

#[test]
fn contexts_do_not_depend_on_technology() {
    for context in CONTEXTS {
        let deps = dependencies(context);
        for forbidden in TECHNOLOGY {
            assert!(
                !deps.contains(forbidden),
                "{context} must stay free of I/O, but depends on {forbidden}"
            );
        }
    }
}

#[test]
fn contexts_do_not_depend_on_adapters_or_on_each_other() {
    for context in CONTEXTS {
        let deps = dependencies(context);
        for other in CONTEXTS.iter().chain(ADAPTERS.iter()) {
            assert!(
                !deps.contains(*other),
                "{context} must not depend on {other}; talk through events or ports"
            );
        }
    }
}

#[test]
fn adapters_do_not_depend_on_each_other() {
    for adapter in ADAPTERS {
        let deps = dependencies(adapter);
        for other in ADAPTERS {
            assert!(
                !deps.contains(other),
                "{adapter} must not depend on the adapter {other}"
            );
        }
    }
}
