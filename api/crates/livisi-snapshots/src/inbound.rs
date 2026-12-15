//! Events this context reacts to, read in its own terms.

use livisi_events::Event;
use serde::{Deserialize, Serialize};

/// The registry was refreshed from the SHC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigRefreshed {
    #[serde(default)]
    pub device_count: usize,
}

impl Event for ConfigRefreshed {
    const TYPE: &'static str = "registry.config_refreshed";

    fn aggregate_id(&self) -> String {
        "config".to_string()
    }
}
