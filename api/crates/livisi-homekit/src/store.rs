//! Keeps the accessory's long-term identity and its pairings across restarts, the same way
//! `livisi-matter` keeps its commissioning pairing: through the gateway's [`ProtocolStore`],
//! made once (at random) and read back from then on.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use livisi_exposure::application::ProtocolStore;
use livisi_exposure::domain::Protocol;
use rand::Rng;
use tokio::sync::watch;

use crate::numbering::{self, Configuration};
use crate::pairing::{AccessoryIdentity, Pairing, PairingStore, forget};

const IDENTITY_KEY: &str = "identity";
const PAIRINGS_KEY: &str = "pairings";
const AIDS_KEY: &str = "aids";
const CONFIGURATION_KEY: &str = "configuration";

/// Set in the length of a kept pairing's name when that controller is not an admin.
const NOT_ADMIN: u16 = 0x8000;

/// Digit strings HAP forbids as setup codes because they are trivially guessable (the same kind
/// of list Matter's own pairing passcodes are checked against).
const FORBIDDEN_SETUP_CODES: [&str; 10] = [
    "00000000", "11111111", "22222222", "33333333", "44444444", "55555555", "66666666", "77777777",
    "12345678", "87654321",
];

fn generate_setup_code() -> String {
    loop {
        let digits: String = (0..8)
            .map(|_| {
                char::from_digit(rand::random::<u32>() % 10, 10).expect("0..=9 is a valid digit")
            })
            .collect();
        if !FORBIDDEN_SETUP_CODES.contains(&digits.as_str()) {
            return digits;
        }
    }
}

/// `XXX-XX-XXX`, the way HAP shows a setup code to a person.
pub fn format_setup_code(raw: &str) -> String {
    format!("{}-{}-{}", &raw[0..3], &raw[3..5], &raw[5..8])
}

/// A stable, locally-administered MAC-address-like identifier: HAP's `username` for this
/// accessory, also used as its mDNS `id`. Locally administered (the `02` prefix) so it can never
/// collide with a real, globally assigned hardware address.
fn generate_username() -> String {
    let mut rng = rand::thread_rng();
    let mut bytes = [0u8; 6];
    rng.fill(&mut bytes);
    bytes[0] = (bytes[0] & 0xFE) | 0x02;
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn encode_identity(username: &str, setup_code: &str, signing_key: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(32 + 2 + username.len() + 1 + setup_code.len());
    out.extend_from_slice(signing_key);
    out.extend_from_slice(&(username.len() as u16).to_le_bytes());
    out.extend_from_slice(username.as_bytes());
    out.push(setup_code.len() as u8);
    out.extend_from_slice(setup_code.as_bytes());
    out
}

fn decode_identity(bytes: &[u8]) -> Option<(String, String, [u8; 32])> {
    if bytes.len() < 32 + 2 {
        return None;
    }
    let mut signing_key = [0u8; 32];
    signing_key.copy_from_slice(&bytes[0..32]);
    let username_len = u16::from_le_bytes([bytes[32], bytes[33]]) as usize;
    let username_start: usize = 34;
    let username_end = username_start.checked_add(username_len)?;
    let username = std::str::from_utf8(bytes.get(username_start..username_end)?).ok()?;
    let setup_code_len = *bytes.get(username_end)? as usize;
    let setup_code_start = username_end + 1;
    let setup_code_end = setup_code_start.checked_add(setup_code_len)?;
    let setup_code = std::str::from_utf8(bytes.get(setup_code_start..setup_code_end)?).ok()?;
    Some((username.to_owned(), setup_code.to_owned(), signing_key))
}

/// Loads the accessory's identity from the store, or makes one at random and keeps it - the
/// setup code and long-term key must never change once a controller has paired against them.
pub async fn load_or_create_identity(
    store: &dyn ProtocolStore,
    protocol: &Protocol,
) -> Result<AccessoryIdentity, String> {
    let kept = store
        .load(protocol, IDENTITY_KEY)
        .await
        .map_err(|error| error.0)?;
    if let Some((username, setup_code, signing_key)) = kept.as_deref().and_then(decode_identity) {
        return Ok(AccessoryIdentity::from_signing_key_bytes(
            username.into_bytes(),
            format_setup_code(&setup_code).into_bytes(),
            signing_key,
        ));
    }
    let username = generate_username();
    let setup_code = generate_setup_code();
    let identity = AccessoryIdentity::generate(
        username.clone().into_bytes(),
        format_setup_code(&setup_code).into_bytes(),
    );
    let encoded = encode_identity(&username, &setup_code, &identity.signing_key_bytes());
    store
        .store(protocol, IDENTITY_KEY, &encoded)
        .await
        .map_err(|error| error.0)?;
    Ok(identity)
}

/// The accessory's device id and its current setup code (`XXX-XX-XXX`), if an identity has already been made -
/// without making one. Used to show the pairing code in the UI even when HomeKit itself is not
/// currently running (no device selected yet).
pub async fn setup_data(
    store: &dyn ProtocolStore,
    protocol: &Protocol,
) -> Result<Option<(String, String)>, String> {
    let kept = store
        .load(protocol, IDENTITY_KEY)
        .await
        .map_err(|error| error.0)?;
    Ok(kept
        .as_deref()
        .and_then(decode_identity)
        .map(|(username, setup_code, _key)| (username, format_setup_code(&setup_code))))
}

/// The `aid` of each device in `wanted`, made the first time a device is offered and then kept.
pub async fn aids_for(
    store: &dyn ProtocolStore,
    protocol: &Protocol,
    wanted: impl Iterator<Item = &str>,
) -> Result<numbering::Assigned, String> {
    let kept = store
        .load(protocol, AIDS_KEY)
        .await
        .map_err(|error| error.0)?
        .map(|bytes| numbering::decode_aids(&bytes))
        .unwrap_or_default();
    let assigned = numbering::assign(kept.clone(), wanted);
    if assigned != kept {
        store
            .store(protocol, AIDS_KEY, &numbering::encode_aids(&assigned))
            .await
            .map_err(|error| error.0)?;
    }
    Ok(assigned)
}

/// The configuration number for accessories with this fingerprint; it grows when they changed
/// since the last run.
pub async fn config_number(
    store: &dyn ProtocolStore,
    protocol: &Protocol,
    fingerprint: &str,
) -> Result<u32, String> {
    let kept = store
        .load(protocol, CONFIGURATION_KEY)
        .await
        .map_err(|error| error.0)?
        .and_then(|bytes| Configuration::decode(&bytes));
    let current = Configuration::following(kept.clone(), fingerprint);
    if kept.as_ref() != Some(&current) {
        store
            .store(protocol, CONFIGURATION_KEY, &current.encode())
            .await
            .map_err(|error| error.0)?;
    }
    Ok(current.number)
}

fn encode_pairings(pairings: &HashMap<Vec<u8>, Pairing>) -> Vec<u8> {
    let mut out = Vec::new();
    for (username, pairing) in pairings {
        let flag = if pairing.admin { 0 } else { NOT_ADMIN };
        out.extend_from_slice(&(username.len() as u16 | flag).to_le_bytes());
        out.extend_from_slice(username);
        out.extend_from_slice(&pairing.public_key);
    }
    out
}

fn decode_pairings(bytes: &[u8]) -> HashMap<Vec<u8>, Pairing> {
    let mut pairings = HashMap::new();
    let mut offset = 0usize;
    while offset + 2 <= bytes.len() {
        let head = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let len = (head & !NOT_ADMIN) as usize;
        offset += 2;
        let Some(username_end) = offset.checked_add(len) else {
            break;
        };
        let Some(key_end) = username_end.checked_add(32) else {
            break;
        };
        let Some(username) = bytes.get(offset..username_end) else {
            break;
        };
        let Some(key_bytes) = bytes.get(username_end..key_end) else {
            break;
        };
        let mut public_key = [0u8; 32];
        public_key.copy_from_slice(key_bytes);
        pairings.insert(
            username.to_vec(),
            Pairing {
                public_key,
                admin: head & NOT_ADMIN == 0,
            },
        );
        offset = key_end;
    }
    pairings
}

/// A [`PairingStore`] backed by the gateway's [`ProtocolStore`]: pairings survive a restart.
/// Reads are served from an in-memory copy (the pairing handshake needs them synchronously);
/// a write updates that copy immediately and persists the new snapshot in the background, so a
/// crash in the narrow window before that background save completes could lose the very latest
/// pairing - acceptable here since pairings change rarely and HomeKit retries on failure.
pub struct PersistentPairingStore {
    pairings: Mutex<HashMap<Vec<u8>, Pairing>>,
    paired: watch::Sender<bool>,
    store: Arc<dyn ProtocolStore>,
    protocol: Protocol,
}

impl PersistentPairingStore {
    pub async fn load(store: Arc<dyn ProtocolStore>, protocol: Protocol) -> Result<Self, String> {
        let kept = store
            .load(&protocol, PAIRINGS_KEY)
            .await
            .map_err(|error| error.0)?;
        let pairings = kept.as_deref().map(decode_pairings).unwrap_or_default();
        Ok(Self {
            paired: watch::Sender::new(!pairings.is_empty()),
            pairings: Mutex::new(pairings),
            store,
            protocol,
        })
    }

    /// Whether anybody is paired, now and whenever that changes.
    pub fn paired(&self) -> watch::Receiver<bool> {
        self.paired.subscribe()
    }

    fn persist(&self, snapshot: HashMap<Vec<u8>, Pairing>) {
        self.paired.send_if_modified(|paired| {
            let now = !snapshot.is_empty();
            std::mem::replace(paired, now) != now
        });
        let store = self.store.clone();
        let protocol = self.protocol.clone();
        tokio::spawn(async move {
            let encoded = encode_pairings(&snapshot);
            if let Err(error) = store.store(&protocol, PAIRINGS_KEY, &encoded).await {
                log::error!("Could not persist a HomeKit pairing: {}", error.0);
            }
        });
    }
}

impl PairingStore for PersistentPairingStore {
    fn add_pairing(&mut self, controller_username: Vec<u8>, pairing: Pairing) {
        let mut pairings = self.pairings.lock().unwrap_or_else(PoisonError::into_inner);
        pairings.insert(controller_username, pairing);
        self.persist(pairings.clone());
    }

    fn get_pairing(&self, controller_username: &[u8]) -> Option<Pairing> {
        self.pairings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(controller_username)
            .copied()
    }

    fn remove_pairing(&mut self, controller_username: &[u8]) {
        let mut pairings = self.pairings.lock().unwrap_or_else(PoisonError::into_inner);
        forget(&mut pairings, controller_username);
        self.persist(pairings.clone());
    }

    fn pairings(&self) -> Vec<(Vec<u8>, Pairing)> {
        self.pairings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(name, pairing)| (name.clone(), *pairing))
            .collect()
    }

    fn is_paired(&self) -> bool {
        !self
            .pairings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;

    fn protocol() -> Protocol {
        Protocol::new("homekit").unwrap()
    }

    fn pairing(key: u8, admin: bool) -> Pairing {
        Pairing {
            public_key: [key; 32],
            admin,
        }
    }

    #[test]
    fn a_setup_code_is_never_one_of_the_forbidden_ones() {
        for _ in 0..200 {
            let code = generate_setup_code();
            assert_eq!(code.len(), 8);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
            assert!(!FORBIDDEN_SETUP_CODES.contains(&code.as_str()));
        }
    }

    #[test]
    fn format_setup_code_inserts_the_hyphens_hap_expects() {
        assert_eq!(format_setup_code("12345678"), "123-45-678");
    }

    #[test]
    fn a_generated_username_is_a_locally_administered_mac_address() {
        let username = generate_username();
        let first_byte = u8::from_str_radix(&username[0..2], 16).unwrap();
        assert_eq!(first_byte & 0x02, 0x02, "must be locally administered");
        assert_eq!(username.len(), 17);
    }

    #[test]
    fn identity_encoding_round_trips() {
        let encoded = encode_identity("AA:BB:CC:DD:EE:FF", "123-45-678", &[7u8; 32]);
        let (username, setup_code, key) = decode_identity(&encoded).unwrap();
        assert_eq!(username, "AA:BB:CC:DD:EE:FF");
        assert_eq!(setup_code, "123-45-678");
        assert_eq!(key, [7u8; 32]);
    }

    #[test]
    fn decode_identity_rejects_truncated_or_malformed_bytes() {
        assert!(decode_identity(&[1, 2, 3]).is_none());
        assert!(decode_identity(&encode_identity("x", "y", &[0u8; 32])[..35]).is_none());
    }

    #[tokio::test]
    async fn a_fresh_store_makes_an_identity_and_keeps_it() {
        let store = Memory::default();
        let made = load_or_create_identity(&store, &protocol()).await.unwrap();
        let again = load_or_create_identity(&store, &protocol()).await.unwrap();
        assert_eq!(made.username, again.username);
        assert_eq!(made.setup_code, again.setup_code);
        assert_eq!(made.signing_key_bytes(), again.signing_key_bytes());
    }

    #[test]
    fn pairings_encoding_round_trips_several_entries() {
        let mut pairings = HashMap::new();
        pairings.insert(b"controller-1".to_vec(), pairing(1, true));
        pairings.insert(b"controller-2".to_vec(), pairing(2, false));
        let encoded = encode_pairings(&pairings);
        assert_eq!(decode_pairings(&encoded), pairings);
    }

    #[tokio::test]
    async fn a_persistent_pairing_store_survives_a_reload() {
        let store: Arc<dyn ProtocolStore> = Arc::new(Memory::default());
        let mut pairing_store = PersistentPairingStore::load(store.clone(), protocol())
            .await
            .unwrap();
        assert!(!pairing_store.is_paired());
        pairing_store.add_pairing(b"controller-1".to_vec(), pairing(9, true));
        assert_eq!(
            pairing_store.get_pairing(b"controller-1"),
            Some(pairing(9, true))
        );

        // The background persist task needs a moment to run.
        tokio::task::yield_now().await;
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let reloaded = PersistentPairingStore::load(store, protocol())
            .await
            .unwrap();
        assert_eq!(
            reloaded.get_pairing(b"controller-1"),
            Some(pairing(9, true))
        );
    }

    #[tokio::test]
    async fn the_code_to_pair_with_is_the_one_shown_dashes_included() {
        let store = Memory::default();
        for _ in 0..2 {
            // Made the first time, read back the second.
            let identity = load_or_create_identity(&store, &protocol()).await.unwrap();
            let (device_id, shown) = setup_data(&store, &protocol()).await.unwrap().unwrap();
            assert_eq!(identity.username, device_id.as_bytes());
            assert_eq!(identity.setup_code, shown.as_bytes());
            assert_eq!(shown.matches('-').count(), 2);
        }
    }

    #[tokio::test]
    async fn everybody_is_forgotten_with_the_last_admin_and_that_is_announced() {
        let store: Arc<dyn ProtocolStore> = Arc::new(Memory::default());
        let mut pairings = PersistentPairingStore::load(store, protocol())
            .await
            .unwrap();
        let mut paired = pairings.paired();
        pairings.add_pairing(b"admin".to_vec(), pairing(1, true));
        pairings.add_pairing(b"guest".to_vec(), pairing(2, false));
        assert!(*paired.borrow_and_update());

        pairings.remove_pairing(b"admin");
        assert!(!pairings.is_paired());
        assert!(paired.has_changed().unwrap());
        assert!(!*paired.borrow_and_update());
    }
}
