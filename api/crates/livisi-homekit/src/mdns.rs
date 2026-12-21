//! mDNS/Bonjour advertisement of a HAP accessory as `_hap._tcp.local.`.
//!
//! The TXT record keys and their meaning, and the category numbers, were cross-checked against
//! HAP-NodeJS's `src/lib/Advertiser.ts` (`CiaoAdvertiser::createTxt`, the `StatusFlag` and
//! `PairingFeatureFlag` enums) and `src/lib/Accessory.ts` (the `Categories` enum).

use crate::setup::{setup_hash, setup_id};
use std::collections::HashMap;

use mdns_sd::{ServiceDaemon, ServiceInfo};

/// `_hap._tcp.local.`, the service type every HAP accessory advertises itself under.
pub const HAP_SERVICE_TYPE: &str = "_hap._tcp.local.";

/// Bit `0x01` of the `sf` TXT record: set while the accessory is not yet paired with any
/// controller, cleared once it is. HAP-NodeJS defines two further status bits
/// (`NOT_JOINED_WIFI`, `PROBLEM_DETECTED`) that do not apply to a wired/already-networked
/// software accessory like this one, so they are always clear here.
const STATUS_FLAG_NOT_PAIRED: u32 = 0x01;

/// HAP accessory categories (`ci` TXT record), as `u16` values from the HAP specification
/// (HAP-NodeJS's `Categories` enum in `src/lib/Accessory.ts`). Only the categories plausibly
/// relevant to this gateway's exposed devices are named; `ci` accepts any value from the
/// specification, named here or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Category {
    Other = 1,
    /// A HAP bridge that fans a home's devices out as several accessories, like this gateway.
    Bridge = 2,
    Fan = 3,
    GarageDoorOpener = 4,
    Lightbulb = 5,
    DoorLock = 6,
    Outlet = 7,
    Switch = 8,
    Thermostat = 9,
    Sensor = 10,
    SecuritySystem = 11,
    Door = 12,
    Window = 13,
    WindowCovering = 14,
    ProgrammableSwitch = 15,
    Sprinkler = 28,
    Faucet = 29,
    ShowerHead = 30,
}

/// Everything needed to build the mDNS announcement for one HAP accessory.
pub struct HapServiceRecord {
    /// The Bonjour instance name shown to controllers, usually the accessory's display name.
    pub name: String,
    /// The TCP port the accessory's HTTP/HAP server listens on.
    pub port: u16,
    /// Configuration number (`c#`): increments every time the accessory's exposed
    /// configuration (its services/characteristics) changes. Must stay stable otherwise, and
    /// must never go backwards.
    pub config_number: u32,
    /// Device id (`id`): six colon-separated hex byte pairs (`"11:22:33:44:55:66"`), the same
    /// shape as a MAC address but not required to be a real one. Must stay stable for the
    /// lifetime of the accessory's pairing identity - changing it looks like a new accessory to
    /// already-paired controllers.
    pub device_id: String,
    /// Model name (`md`): free text, shown to the user during pairing.
    pub model: String,
    /// Category identifier (`ci`).
    pub category: Category,
    /// Whether the accessory is currently paired with at least one controller. Drives the
    /// `sf` (status flags) TXT record.
    pub paired: bool,
}

impl HapServiceRecord {
    /// Builds the TXT record map HAP requires, as plain strings (the shape `mdns-sd`'s
    /// [`ServiceInfo::new`] expects via its `IntoTxtProperties` support for
    /// `HashMap<String, String>`).
    pub fn txt_records(&self) -> HashMap<String, String> {
        let mut status_flags = 0u32;
        if !self.paired {
            status_flags |= STATUS_FLAG_NOT_PAIRED;
        }

        let mut txt = HashMap::new();
        txt.insert("c#".to_owned(), self.config_number.to_string());
        // No pairing feature flags apply to a software-only accessory (no MFi hardware
        // authentication, no extra pairing features), so `ff` is always "0".
        txt.insert("ff".to_owned(), "0".to_owned());
        txt.insert("id".to_owned(), self.device_id.clone());
        txt.insert("md".to_owned(), self.model.clone());
        txt.insert("pv".to_owned(), "1.1".to_owned());
        txt.insert("s#".to_owned(), "1".to_owned());
        txt.insert("sf".to_owned(), status_flags.to_string());
        txt.insert("ci".to_owned(), (self.category as u16).to_string());
        txt.insert(
            "sh".to_owned(),
            setup_hash(&setup_id(&self.device_id), &self.device_id),
        );
        txt
    }
}

/// Error registering or updating a HAP service announcement.
#[derive(Debug, thiserror::Error)]
pub enum MdnsError {
    #[error("failed to start the mDNS daemon: {0}")]
    DaemonStart(#[source] mdns_sd::Error),
    #[error("failed to build the mDNS service record: {0}")]
    ServiceInfo(#[source] mdns_sd::Error),
    #[error("failed to register the mDNS service: {0}")]
    Register(#[source] mdns_sd::Error),
    #[error("failed to unregister the mDNS service: {0}")]
    Unregister(#[source] mdns_sd::Error),
}

/// Advertises a single HAP accessory over mDNS.
///
/// HAP requires re-announcing the service (a fresh `ServiceInfo` with the same instance name)
/// whenever `config_number` or `paired` changes, since both are carried in the TXT record set
/// that controllers cache; [`HapAdvertiser::update`] does this by registering it again.
///
/// Live registration talks to the network and is not exercised by this crate's unit tests (see
/// the tests module below): it needs a real mDNS responder and is deferred to
/// integration/manual testing.
pub struct HapAdvertiser {
    daemon: ServiceDaemon,
    fullname: Option<String>,
}

impl HapAdvertiser {
    /// Starts the mDNS daemon this advertiser will use. Does not announce anything yet; call
    /// [`HapAdvertiser::update`] to publish (or republish) a record.
    pub fn new() -> Result<Self, MdnsError> {
        let daemon = ServiceDaemon::new().map_err(MdnsError::DaemonStart)?;
        Ok(Self {
            daemon,
            fullname: None,
        })
    }

    /// Registers `record`, replacing any previously announced record for this advertiser.
    ///
    /// `host_name` is the mDNS hostname to resolve the service to (for example
    /// `"<device-id>.local."`); `addrs` are the IP addresses to advertise it on.
    pub fn update(
        &mut self,
        record: &HapServiceRecord,
        host_name: &str,
        addrs: &[std::net::IpAddr],
    ) -> Result<(), MdnsError> {
        let ip_strings: Vec<String> = addrs.iter().map(std::net::IpAddr::to_string).collect();
        let info = ServiceInfo::new(
            HAP_SERVICE_TYPE,
            &record.name,
            host_name,
            ip_strings.as_slice(),
            record.port,
            record.txt_records(),
        )
        .map_err(MdnsError::ServiceInfo)?;

        // The daemon re-announces a service it knows already. Unregistering that one first would
        // tell the controllers it went away, in the middle of their pairing.
        let fullname = info.get_fullname().to_owned();
        if let Some(previous) = self.fullname.replace(fullname.clone())
            && previous != fullname
        {
            // Best-effort: if it is gone already, there is nothing to undo.
            let _ = self.daemon.unregister(&previous);
        }
        self.daemon.register(info).map_err(MdnsError::Register)
    }

    /// Withdraws the current announcement, if any.
    pub fn stop(&mut self) -> Result<(), MdnsError> {
        if let Some(fullname) = self.fullname.take() {
            self.daemon
                .unregister(&fullname)
                .map(|_receiver| ())
                .map_err(MdnsError::Unregister)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_record() -> HapServiceRecord {
        HapServiceRecord {
            name: "Living Room Gateway".to_owned(),
            port: 5001,
            config_number: 3,
            device_id: "11:22:33:44:55:66".to_owned(),
            model: "LIVISI-Gateway-1".to_owned(),
            category: Category::Other,
            paired: false,
        }
    }

    #[test]
    fn builds_the_expected_txt_keys_and_values_when_unpaired() {
        let txt = sample_record().txt_records();

        assert_eq!(txt.get("c#"), Some(&"3".to_owned()));
        assert_eq!(txt.get("ff"), Some(&"0".to_owned()));
        assert_eq!(txt.get("id"), Some(&"11:22:33:44:55:66".to_owned()));
        assert_eq!(txt.get("md"), Some(&"LIVISI-Gateway-1".to_owned()));
        assert_eq!(txt.get("pv"), Some(&"1.1".to_owned()));
        assert_eq!(txt.get("s#"), Some(&"1".to_owned()));
        assert_eq!(txt.get("sf"), Some(&"1".to_owned())); // NOT_PAIRED bit set
        assert_eq!(txt.get("ci"), Some(&"1".to_owned())); // Category::Other
        let id = setup_id("11:22:33:44:55:66");
        assert_eq!(txt.get("sh"), Some(&setup_hash(&id, "11:22:33:44:55:66")));
    }

    #[test]
    fn clears_the_not_paired_status_bit_once_paired() {
        let mut record = sample_record();
        record.paired = true;

        let txt = record.txt_records();

        assert_eq!(txt.get("sf"), Some(&"0".to_owned()));
    }

    #[test]
    fn category_numbers_match_the_hap_specification() {
        assert_eq!(Category::Switch as u16, 8);
        assert_eq!(Category::Lightbulb as u16, 5);
        assert_eq!(Category::Thermostat as u16, 9);
        assert_eq!(Category::Sensor as u16, 10);
    }
}
