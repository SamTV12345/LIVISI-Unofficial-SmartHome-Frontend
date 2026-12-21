use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use crate::application::ports::{
    AccessError, ExposureStore, HomeAccess, StateChanges, StateStream, StoreError,
};
use crate::domain::{Command, DeviceId, ExposedDevice, Protocol, StateChange};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExposureError {
    /// The home has no such device, or it has nothing to expose.
    UnknownDevice,
    /// The device exists but is not selected for this protocol.
    NotExposed,
    /// The device cannot do what the command asks.
    Unsupported,
    Home(AccessError),
    Store(StoreError),
}

impl From<AccessError> for ExposureError {
    fn from(error: AccessError) -> Self {
        Self::Home(error)
    }
}

impl From<StoreError> for ExposureError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// The use cases a protocol adapter and the settings screen share.
#[derive(Clone)]
pub struct ExposureService {
    home: Arc<dyn HomeAccess>,
    changes: Arc<dyn StateChanges>,
    store: Arc<dyn ExposureStore>,
    /// The protocols that are switched on; one that is not here sees no devices.
    enabled: Arc<Mutex<HashSet<Protocol>>>,
    /// The selection per protocol, so that a change need not ask the database.
    selection: Arc<Mutex<HashMap<Protocol, BTreeSet<DeviceId>>>>,
    /// The protocols whose adapter serves devices right now.
    running: Arc<Mutex<HashSet<Protocol>>>,
}

/// An adapter serves devices for as long as it holds this.
#[must_use]
pub struct Running {
    protocol: Protocol,
    running: Arc<Mutex<HashSet<Protocol>>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.protocol);
    }
}

impl ExposureService {
    pub fn new(
        home: Arc<dyn HomeAccess>,
        changes: Arc<dyn StateChanges>,
        store: Arc<dyn ExposureStore>,
    ) -> Self {
        Self {
            home,
            changes,
            store,
            enabled: Arc::default(),
            selection: Arc::default(),
            running: Arc::default(),
        }
    }

    /// Reads whether the protocol is switched on. `initial` is what counts, and is kept, when
    /// nobody has decided yet.
    pub async fn load_enabled(
        &self,
        protocol: &Protocol,
        initial: bool,
    ) -> Result<bool, ExposureError> {
        let enabled = self.store.enabled_or(protocol, initial).await?;
        self.remember_enabled(protocol, enabled);
        Ok(enabled)
    }

    /// Switches a protocol on or off. The selection of its devices is kept.
    pub async fn set_enabled(
        &self,
        protocol: &Protocol,
        enabled: bool,
    ) -> Result<(), ExposureError> {
        self.store.set_enabled(protocol, enabled).await?;
        self.remember_enabled(protocol, enabled);
        Ok(())
    }

    fn remember_enabled(&self, protocol: &Protocol, enabled: bool) {
        let mut known = self.enabled.lock().unwrap_or_else(PoisonError::into_inner);
        if enabled {
            known.insert(protocol.clone());
        } else {
            known.remove(protocol);
        }
    }

    pub fn is_enabled(&self, protocol: &Protocol) -> bool {
        self.enabled
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(protocol)
    }

    /// An adapter says that it serves its devices now, until the returned value is dropped.
    pub fn running(&self, protocol: &Protocol) -> Running {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(protocol.clone());
        Running {
            protocol: protocol.clone(),
            running: self.running.clone(),
        }
    }

    /// Whether the protocol is switched on and devices are selected for it, but nobody serves them.
    pub async fn is_down(&self, protocol: &Protocol) -> Result<bool, ExposureError> {
        let running = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(protocol);
        Ok(self.is_enabled(protocol) && !running && !self.selected(protocol).await?.is_empty())
    }

    async fn selected(&self, protocol: &Protocol) -> Result<BTreeSet<DeviceId>, StoreError> {
        let cached = self
            .selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(protocol)
            .cloned();
        if let Some(cached) = cached {
            return Ok(cached);
        }
        let loaded: BTreeSet<DeviceId> = self.store.selected(protocol).await?.into_iter().collect();
        self.selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(protocol.clone(), loaded.clone());
        Ok(loaded)
    }

    /// Everything the home can expose, selected or not, for the settings screen.
    pub async fn candidates(&self) -> Result<Vec<ExposedDevice>, ExposureError> {
        Ok(self.home.devices().await?)
    }

    /// The devices chosen for the protocol, also while it is switched off.
    pub async fn selection(
        &self,
        protocol: &Protocol,
    ) -> Result<BTreeSet<DeviceId>, ExposureError> {
        Ok(self.selected(protocol).await?)
    }

    /// The devices this protocol may see, with their current state; none while it is switched off.
    pub async fn exposed(&self, protocol: &Protocol) -> Result<Vec<ExposedDevice>, ExposureError> {
        if !self.is_enabled(protocol) {
            return Ok(Vec::new());
        }
        let selected = self.selected(protocol).await?;
        let devices = self.home.devices().await?;
        Ok(devices
            .into_iter()
            .filter(|device| selected.contains(&device.id))
            .collect())
    }

    /// Lets a protocol see a device, or stops it from seeing it.
    pub async fn select(
        &self,
        protocol: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), ExposureError> {
        // Only a device that can be exposed is worth keeping; removing is always allowed.
        if selected
            && !self
                .home
                .devices()
                .await?
                .iter()
                .any(|known| &known.id == device)
        {
            return Err(ExposureError::UnknownDevice);
        }
        self.store.set_selected(protocol, device, selected).await?;
        let mut cache = self
            .selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entry = cache.entry(protocol.clone()).or_default();
        if selected {
            entry.insert(device.clone());
        } else {
            entry.remove(device);
        }
        Ok(())
    }

    /// Carries out what a protocol asks, if it is switched on, the device is selected for it and
    /// can do it.
    pub async fn command(
        &self,
        protocol: &Protocol,
        device: &DeviceId,
        command: Command,
    ) -> Result<(), ExposureError> {
        if !self.is_enabled(protocol) || !self.selected(protocol).await?.contains(device) {
            return Err(ExposureError::NotExposed);
        }
        let known = self.home.devices().await?;
        let target = known
            .iter()
            .find(|known| &known.id == device)
            .ok_or(ExposureError::UnknownDevice)?;
        if !target.can(command.needs()) {
            return Err(ExposureError::Unsupported);
        }
        Ok(self.home.send(device, command).await?)
    }

    /// The changes this protocol is allowed to see.
    pub fn changes(&self, protocol: &Protocol) -> ChangeFeed {
        ChangeFeed {
            stream: self.changes.subscribe(),
            service: self.clone(),
            protocol: protocol.clone(),
        }
    }
}

pub struct ChangeFeed {
    stream: Box<dyn StateStream>,
    service: ExposureService,
    protocol: Protocol,
}

impl ChangeFeed {
    /// The next change for a selected device. `Resync` always gets through, and so does the
    /// removal of a device that was selected.
    pub async fn next(&mut self) -> Option<StateChange> {
        loop {
            let change = self.stream.next().await?;
            let selected = match self.service.selected(&self.protocol).await {
                Ok(selected) => selected,
                // Better to make the listener read everything again than to drop the change.
                Err(_) => return Some(StateChange::Resync),
            };
            match &change {
                StateChange::Resync => return Some(change),
                StateChange::Changed(device) if selected.contains(&device.id) => {
                    return Some(change);
                }
                StateChange::Removed(id) if selected.contains(id) => return Some(change),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
