//! What exposure needs from the outside. The composition root implements these.

use async_trait::async_trait;

use crate::domain::{Command, DeviceId, ExposedDevice, Protocol, StateChange};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessError(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

/// The home, as exposure sees it.
#[async_trait]
pub trait HomeAccess: Send + Sync {
    /// Every device that has at least one ability, with its current state.
    async fn devices(&self) -> Result<Vec<ExposedDevice>, AccessError>;
    /// Hands a command to the home. Nothing is kept for later if the home cannot take it now.
    async fn send(&self, device: &DeviceId, command: Command) -> Result<(), AccessError>;
}

/// Where changes of the home arrive. Not durable: after a restart the listener reads the
/// state again instead of replaying what it missed.
pub trait StateChanges: Send + Sync {
    fn subscribe(&self) -> Box<dyn StateStream>;
}

#[async_trait]
pub trait StateStream: Send {
    /// The next change; `None` when the source is gone for good.
    async fn next(&mut self) -> Option<StateChange>;
}

/// Which protocols are switched on and which devices each may see.
#[async_trait]
pub trait ExposureStore: Send + Sync {
    /// Whether the protocol is switched on. The first time it is asked, `initial` is kept as the
    /// answer; after that `initial` no longer counts.
    async fn enabled_or(&self, protocol: &Protocol, initial: bool) -> Result<bool, StoreError>;
    async fn set_enabled(&self, protocol: &Protocol, enabled: bool) -> Result<(), StoreError>;
    async fn selected(&self, protocol: &Protocol) -> Result<Vec<DeviceId>, StoreError>;
    async fn set_selected(
        &self,
        protocol: &Protocol,
        device: &DeviceId,
        selected: bool,
    ) -> Result<(), StoreError>;
}

/// Small named blobs a protocol keeps between runs (its pairings, its pairing code).
/// The protocol decides what they mean; exposure only holds them.
#[async_trait]
pub trait ProtocolStore: Send + Sync {
    async fn load(&self, protocol: &Protocol, key: &str) -> Result<Option<Vec<u8>>, StoreError>;
    async fn store(&self, protocol: &Protocol, key: &str, value: &[u8]) -> Result<(), StoreError>;
    async fn remove(&self, protocol: &Protocol, key: &str) -> Result<(), StoreError>;
}
