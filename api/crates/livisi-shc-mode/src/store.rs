//! The driven port: what the SHC engine must not forget across restarts.
//!
//! The engine (the core) declares what it needs; an adapter (`livisi-postgres`)
//! implements it against a database. This keeps the engine ignorant of storage,
//! and lets the public adapter serve the private engine without seeing it.

use async_trait::async_trait;

/// A device the gateway has paired, found by its radio address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    /// The device's SGTIN, which keys its printed device key.
    pub sgtin: String,
    /// The security sequence last seen from the device.
    pub security_sequence: [u8; 4],
}

/// What the user gave a paired device when adding it: a name and the room it is in. Both are
/// optional, because a device that has paired but not yet been added through the UI has neither.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceMeta {
    /// The friendly name the user typed, e.g. "Stehlampe".
    pub name: Option<String>,
    /// The location id the device was put in, e.g. "/location/room-1".
    pub location: Option<String>,
    /// The device's own type, read from its inclusion request (e.g. "PSS"). Set at pairing time,
    /// so the gateway can list the device typed like the original app rather than as a bare radio
    /// address. Empty/`None` when the type could not be read.
    pub device_type: Option<String>,
    /// What the UI keeps with the device, as JSON: the category it belongs to and its picture.
    pub tags: Option<String>,
}

/// A room the user created. Standalone keeps these itself, since there is no SHC to own them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLocation {
    /// The id the UI assigned, e.g. a 32-hex string.
    pub id: String,
    /// The room's name, e.g. "Schlafzimmer".
    pub name: String,
    /// The room type, e.g. "Bedroom".
    pub kind: String,
}

/// The gateway's own network key, the device keys the user supplied, and the
/// devices the gateway has paired. Errors are returned as a message, as the rest
/// of the storage layer does.
#[async_trait]
pub trait ShcStore: Send + Sync {
    /// The gateway's own 16-byte network key: the stored one, or `fresh` if there
    /// is none yet (then it is kept from now on). Minting `fresh` is the caller's
    /// job, so this port invents no keys of its own.
    async fn network_key(&self, fresh: &[u8; 16]) -> Result<[u8; 16], String>;

    /// The key printed for the device with this SGTIN, as stored (the engine knows
    /// its encoding); `None` if the user has not supplied it.
    async fn device_key(&self, sgtin: &str) -> Result<Option<String>, String>;

    /// Every device key on file, as `(sgtin, stored key)` pairs. The engine loads
    /// these once at startup so it can match an SGTIN heard on air without a
    /// database round-trip on the packet path.
    async fn device_keys(&self) -> Result<Vec<(String, String)>, String>;

    /// Remember that the device at `address` is paired as `sgtin`, with the last security sequence
    /// seen from it and the `device_type` it announced (e.g. "PSS"; empty when unknown). Replaces
    /// any earlier pairing of that address, but keeps a name/room already given to it.
    async fn remember_pairing(
        &self,
        address: &str,
        sgtin: &str,
        security_sequence: [u8; 4],
        device_type: &str,
    ) -> Result<(), String>;

    /// The device paired at `address`, if any.
    async fn pairing(&self, address: &str) -> Result<Option<Pairing>, String>;

    /// Every paired device on file, as `(address, pairing)`. The standalone controller loads
    /// these to list the gateway's own devices without talking to an SHC.
    async fn paired_devices(&self) -> Result<Vec<(String, Pairing)>, String>;

    /// Remember the name and room the user gave the device at `address` when adding it. Replaces
    /// any earlier name/room of that device. The default does nothing, for adapters that keep no
    /// device metadata.
    async fn set_device_meta(
        &self,
        _address: &str,
        _name: Option<&str>,
        _location: Option<&str>,
    ) -> Result<(), String> {
        Ok(())
    }

    /// Remember what the UI keeps with the device at `address`, as JSON. The default does nothing,
    /// for adapters that keep no device metadata.
    async fn set_device_tags(&self, _address: &str, _tags: &str) -> Result<(), String> {
        Ok(())
    }

    /// Forget the device at `address` with everything the user gave it. Whether there was one.
    async fn forget_device(&self, _address: &str) -> Result<bool, String> {
        Err("This store cannot forget a device".to_string())
    }

    /// The name and room on file for each paired device that has one, as `(address, meta)`. The
    /// standalone controller merges these into the device list. The default is empty.
    async fn device_meta(&self) -> Result<Vec<(String, DeviceMeta)>, String> {
        Ok(Vec::new())
    }

    /// What the user told about the home itself, like where it is, as JSON. `None` if nothing yet.
    async fn home_setup(&self) -> Result<Option<String>, String> {
        Ok(None)
    }

    /// Remember what the user told about the home itself, in place of what was there.
    async fn save_home_setup(&self, _setup: &str) -> Result<(), String> {
        Err("This store cannot keep the home setup".to_string())
    }

    /// Create or update a room (by its id). The default does nothing, for adapters that keep no
    /// rooms (standalone keeps them; proxy's rooms belong to the SHC).
    async fn save_location(&self, _id: &str, _name: &str, _kind: &str) -> Result<(), String> {
        Ok(())
    }

    /// Every room on file. The default is empty.
    async fn locations(&self) -> Result<Vec<StoredLocation>, String> {
        Ok(Vec::new())
    }

    /// Remove a room by its id. The default does nothing.
    async fn remove_location(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
}
