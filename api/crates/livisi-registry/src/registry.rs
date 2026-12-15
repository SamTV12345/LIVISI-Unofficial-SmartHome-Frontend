use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use livisi_shc::SocketEvent;
use serde_json::Value;

use crate::data::Data;
use crate::events::RegistryEvent;

/// The shared handle to the registry's state. Cloning is cheap; every clone
/// sees the same data.
#[derive(Clone, Default)]
pub struct Registry {
    data: Arc<Mutex<Data>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the state. Keep `read` short: it blocks writers.
    pub fn read<R>(&self, read: impl FnOnce(&Data) -> R) -> R {
        read(&self.lock())
    }

    /// Changes the state, e.g. to take over a refresh from the SHC.
    pub fn write<R>(&self, write: impl FnOnce(&mut Data) -> R) -> R {
        write(&mut self.lock())
    }

    /// Applies an event of the SHC; the returned events tell what it meant.
    pub fn apply_socket_event(&self, event: &mut SocketEvent) -> Vec<RegistryEvent> {
        self.write(|data| data.handle_socket_event(event))
    }

    /// The first-generation SHC ("Classic") shows up as a device of type
    /// "SHC"; the second generation uses "SHCA".
    pub fn is_classic_controller(&self) -> bool {
        self.read(|data| data.devices.values().any(|device| device.r#type == "SHC"))
    }

    /// The configuration as JSON, for snapshots. `None` while the registry
    /// has no devices, so an empty state never overwrites a good snapshot.
    pub fn export(&self) -> Option<Value> {
        self.read(|data| {
            if data.devices.is_empty() {
                log::warn!("Nothing to export: no devices in the registry.");
                return None;
            }
            serde_json::to_value(data).ok()
        })
    }

    /// Replaces the state with a previously exported configuration.
    pub fn import(&self, value: Value) -> Result<(), String> {
        let data: Data = serde_json::from_value(value)
            .map_err(|err| format!("Could not deserialize config snapshot: {}", err))?;
        self.write(|current| current.clone_from(&data));
        Ok(())
    }
}
