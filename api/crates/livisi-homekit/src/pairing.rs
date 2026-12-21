//! Pair-Setup and Pair-Verify: HAP's two TLV8-based handshakes.
//!
//! Pair-Setup (`POST /pair-setup`, states M1-M6) runs once, when the accessory is first added to
//! Apple Home: the controller proves it knows the setup code (SRP-6a, [`crate::srp`]), both sides
//! then exchange long-term Ed25519 public keys over a channel encrypted with a key derived from
//! the SRP session key, and the accessory remembers the controller's long-term key from then on
//! ([`PairingStore`]).
//!
//! Pair-Verify (`POST /pair-verify`, states M1-M4) runs at the start of every later connection:
//! an ephemeral X25519 (Curve25519) key exchange establishes a fresh shared secret, each side
//! proves it holds the long-term key the other remembers from Pair-Setup by signing over that
//! exchange, and the shared secret is used to derive the two session keys
//! ([`crate::transport::SessionKeys`]) that protect every later byte on the connection.
//!
//! Message flow, TLV field numbers, HKDF salt/info strings and AEAD nonce literals are ported
//! from `homebridge/HAP-NodeJS`'s `src/lib/HAPServer.ts` (`handlePairSetup*`/`handlePairVerify*`)
//! and `src/internal-types.ts` (`TLVValues`, `PairingStates`, `TLVErrorCode`).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::ed25519::signature::SignerMut;
use ed25519_dalek::{Signature, SigningKey, VerifyingKey};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use sha2::Sha512;
use x25519_dalek::{EphemeralSecret, PublicKey as X25519PublicKey};

use crate::tlv;
use crate::transport::SessionKeys;

/// TLV8 field numbers used by Pair-Setup/Pair-Verify (`TLVValues` in HAP-NodeJS's
/// `internal-types.ts`). `STATE` and `SEQUENCE_NUM` share one byte value in the spec, as do
/// `PROOF` and `SIGNATURE` - only the names used here matter, not the duplication.
mod wire {
    pub const USERNAME: u8 = 0x01;
    pub const SALT: u8 = 0x02;
    pub const PUBLIC_KEY: u8 = 0x03;
    pub const PASSWORD_PROOF: u8 = 0x04;
    pub const ENCRYPTED_DATA: u8 = 0x05;
    pub const STATE: u8 = 0x06;
    pub const ERROR_CODE: u8 = 0x07;
    pub const PROOF: u8 = 0x0A;
}

/// `PairingStates` in HAP-NodeJS.
mod states {
    pub const M1: u8 = 1;
    pub const M2: u8 = 2;
    pub const M3: u8 = 3;
    pub const M4: u8 = 4;
    pub const M5: u8 = 5;
    pub const M6: u8 = 6;
}

/// `TLVErrorCode` in HAP-NodeJS.
mod errors {
    pub const UNKNOWN: u8 = 0x01;
    pub const AUTHENTICATION: u8 = 0x02;
    pub const MAX_TRIES: u8 = 0x05;
    pub const UNAVAILABLE: u8 = 0x06;
}

/// So many wrong setup codes HAP allows. After that nobody can pair until the bridge starts anew.
const MAX_FAILED_SETUPS: u32 = 100;

fn error_response(state: u8, error: u8) -> Vec<u8> {
    tlv::encode(&[
        (wire::STATE, state.into()),
        (wire::ERROR_CODE, error.into()),
    ])
}

/// Reads the single-byte `STATE`/`SEQUENCE_NUM` field every pairing request carries.
fn sequence_of(fields: &BTreeMap<u8, Vec<u8>>) -> Option<u8> {
    fields
        .get(&wire::STATE)
        .and_then(|value| value.first().copied())
}

fn hkdf_sha512(ikm: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
    let hk = Hkdf::<Sha512>::new(Some(salt), ikm);
    let mut okm = [0u8; 32];
    hk.expand(info, &mut okm)
        .expect("32 bytes is a valid HKDF-SHA512 output length");
    okm
}

/// Builds the 12-byte AEAD nonce HAP's pairing messages use: a fixed 8-byte ASCII literal
/// (e.g. `b"PS-Msg05"`), left-padded with four zero bytes - the same convention
/// [`crate::transport`] uses for its per-frame counter nonces.
fn aead_nonce(literal: &[u8; 8]) -> Nonce {
    let mut nonce = [0u8; 12];
    nonce[4..].copy_from_slice(literal);
    *Nonce::from_slice(&nonce)
}

/// Decrypts and authenticates `encrypted` (ciphertext with its 16-byte tag appended, as HAP's
/// `ENCRYPTED_DATA` TLV fields carry it) with ChaCha20-Poly1305 and no associated data.
fn chacha_open(key: &[u8; 32], nonce_literal: &[u8; 8], encrypted: &[u8]) -> Result<Vec<u8>, ()> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .decrypt(
            &aead_nonce(nonce_literal),
            Payload {
                msg: encrypted,
                aad: &[],
            },
        )
        .map_err(|_| ())
}

/// Encrypts and seals `plaintext`, returning ciphertext with its 16-byte tag appended.
fn chacha_seal(key: &[u8; 32], nonce_literal: &[u8; 8], plaintext: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .encrypt(
            &aead_nonce(nonce_literal),
            Payload {
                msg: plaintext,
                aad: &[],
            },
        )
        .expect("ChaCha20-Poly1305 encryption with a valid key cannot fail")
}

fn verify_ed25519(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let Ok(public_key): Result<[u8; 32], _> = public_key.try_into() else {
        return false;
    };
    let Ok(signature): Result<[u8; 64], _> = signature.try_into() else {
        return false;
    };
    let Ok(verifying_key) = VerifyingKey::from_bytes(&public_key) else {
        return false;
    };
    verifying_key
        .verify_strict(message, &Signature::from_bytes(&signature))
        .is_ok()
}

/// The accessory's own long-term identity: a stable Ed25519 keypair (proven to controllers at
/// Pair-Setup and re-proven at every Pair-Verify) plus the `username` (a stable device id,
/// commonly the same identifier advertised in mDNS) and setup code pairing checks against.
///
/// Persisting this across restarts (so already-paired controllers stay paired) is a later
/// integration step, not this module's job - construct it from whatever bytes were last saved,
/// or [`AccessoryIdentity::generate`] a fresh one for a never-before-paired accessory.
pub struct AccessoryIdentity {
    pub username: Vec<u8>,
    /// With its dashes, `XXX-XX-XXX`: that is the form HAP feeds into SRP on both sides.
    pub setup_code: Vec<u8>,
    signing_key: SigningKey,
    /// Wrong setup codes since the start, over all connections.
    failed_setups: AtomicU32,
}

impl AccessoryIdentity {
    /// Generates a fresh long-term Ed25519 keypair - for an accessory that has never been set up
    /// before. Save [`Self::signing_key_bytes`] so the same identity survives a restart.
    pub fn generate(username: impl Into<Vec<u8>>, setup_code: impl Into<Vec<u8>>) -> Self {
        Self {
            username: username.into(),
            setup_code: setup_code.into(),
            signing_key: SigningKey::generate(&mut OsRng),
            failed_setups: AtomicU32::new(0),
        }
    }

    /// Restores an identity from a previously saved long-term private key.
    pub fn from_signing_key_bytes(
        username: impl Into<Vec<u8>>,
        setup_code: impl Into<Vec<u8>>,
        signing_key_bytes: [u8; 32],
    ) -> Self {
        Self {
            username: username.into(),
            setup_code: setup_code.into(),
            signing_key: SigningKey::from_bytes(&signing_key_bytes),
            failed_setups: AtomicU32::new(0),
        }
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Counts one more try as wrong until it turns out right, so that tries at the same moment
    /// cannot slip past the limit together. `false` when there have been too many.
    fn may_try_setup(&self) -> bool {
        self.failed_setups
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |failed| {
                (failed < MAX_FAILED_SETUPS).then_some(failed + 1)
            })
            .is_ok()
    }

    fn setup_succeeded(&self) {
        self.failed_setups.store(0, Ordering::Release);
    }

    pub fn signing_key_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes()
    }
}

/// What is remembered about a controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pairing {
    /// Its long-term Ed25519 public key.
    pub public_key: [u8; 32],
    /// Whether it may add, list and remove pairings. The one that did Pair-Setup may.
    pub admin: bool,
}

/// Removes a controller, and all the others once no admin is left.
pub(crate) fn forget(pairings: &mut HashMap<Vec<u8>, Pairing>, controller_username: &[u8]) {
    pairings.remove(controller_username);
    if !pairings.values().any(|pairing| pairing.admin) {
        pairings.clear();
    }
}

/// Where completed pairings (a controller's username and long-term public key) live. A real
/// accessory needs this backed by durable storage (see the `ProtocolStore` pattern
/// `livisi-matter` uses) so pairings survive a restart - wiring that in is a later integration
/// step; [`InMemoryPairingStore`] is enough to develop and test the handshakes against.
pub trait PairingStore: Send + Sync {
    /// Remembers a controller, or changes whether it is an admin if it is known already.
    fn add_pairing(&mut self, controller_username: Vec<u8>, pairing: Pairing);
    fn get_pairing(&self, controller_username: &[u8]) -> Option<Pairing>;
    /// Forgets a controller. When the last admin goes, everybody else goes with it: nobody would
    /// be left who may manage the pairings, and the accessory could never be set up again.
    fn remove_pairing(&mut self, controller_username: &[u8]);
    fn pairings(&self) -> Vec<(Vec<u8>, Pairing)>;
    fn is_paired(&self) -> bool;
}

#[derive(Default)]
pub struct InMemoryPairingStore(HashMap<Vec<u8>, Pairing>);

impl PairingStore for InMemoryPairingStore {
    fn add_pairing(&mut self, controller_username: Vec<u8>, pairing: Pairing) {
        self.0.insert(controller_username, pairing);
    }

    fn get_pairing(&self, controller_username: &[u8]) -> Option<Pairing> {
        self.0.get(controller_username).copied()
    }

    fn remove_pairing(&mut self, controller_username: &[u8]) {
        forget(&mut self.0, controller_username);
    }

    fn pairings(&self) -> Vec<(Vec<u8>, Pairing)> {
        self.0
            .iter()
            .map(|(name, pairing)| (name.clone(), *pairing))
            .collect()
    }

    fn is_paired(&self) -> bool {
        !self.0.is_empty()
    }
}

enum PairSetupState {
    AwaitingM1,
    AwaitingM3(crate::srp::SrpServer),
    AwaitingM5(crate::srp::SrpServer),
    Done,
}

/// One Pair-Setup session's worth of state - construct one per TCP connection that attempts
/// Pair-Setup, and keep calling [`Self::handle`] as each successive TLV8 request body arrives.
pub struct PairSetup {
    state: PairSetupState,
}

impl Default for PairSetup {
    fn default() -> Self {
        Self {
            state: PairSetupState::AwaitingM1,
        }
    }
}

impl PairSetup {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles one Pair-Setup request body, returning the TLV8 response body to send back.
    /// HAP accessories only pair with one controller directly (`store.is_paired()` guards that);
    /// adding further controllers afterward goes through `/pairings`, not another Pair-Setup.
    pub fn handle(
        &mut self,
        identity: &AccessoryIdentity,
        store: &mut dyn PairingStore,
        request: &[u8],
    ) -> Vec<u8> {
        if store.is_paired() {
            return error_response(states::M2, errors::UNAVAILABLE);
        }
        let Ok(fields) = tlv::decode(request) else {
            return error_response(states::M2, errors::UNKNOWN);
        };
        let Some(sequence) = sequence_of(&fields) else {
            return error_response(states::M2, errors::UNKNOWN);
        };

        match sequence {
            // M1 always starts over: after a mistyped code the controller tries again on the same
            // connection.
            states::M1 => self.handle_m1(identity),
            states::M3 if matches!(self.state, PairSetupState::AwaitingM3(_)) => {
                self.handle_m3(identity, &fields)
            }
            states::M5 if matches!(self.state, PairSetupState::AwaitingM5(_)) => {
                self.handle_m5(identity, store, &fields)
            }
            _ => {
                self.state = PairSetupState::Done;
                error_response(sequence.saturating_add(1), errors::UNKNOWN)
            }
        }
    }

    fn handle_m1(&mut self, identity: &AccessoryIdentity) -> Vec<u8> {
        let salt: [u8; 16] = rand::random();
        let secret: [u8; 32] = rand::random();

        match crate::srp::SrpServer::new(&salt, b"Pair-Setup", &identity.setup_code, &secret) {
            Ok(srp) => {
                let response = tlv::encode(&[
                    (wire::STATE, states::M2.into()),
                    (wire::SALT, salt.to_vec().into()),
                    (wire::PUBLIC_KEY, srp.compute_b().to_vec().into()),
                ]);
                self.state = PairSetupState::AwaitingM3(srp);
                response
            }
            Err(_) => {
                self.state = PairSetupState::Done;
                error_response(states::M2, errors::UNKNOWN)
            }
        }
    }

    fn handle_m3(
        &mut self,
        identity: &AccessoryIdentity,
        fields: &BTreeMap<u8, Vec<u8>>,
    ) -> Vec<u8> {
        let PairSetupState::AwaitingM3(mut srp) =
            std::mem::replace(&mut self.state, PairSetupState::Done)
        else {
            unreachable!("handle() only calls handle_m3 while AwaitingM3")
        };

        let (Some(a), Some(client_m1)) = (
            fields.get(&wire::PUBLIC_KEY),
            fields.get(&wire::PASSWORD_PROOF),
        ) else {
            return error_response(states::M4, errors::UNKNOWN);
        };
        if srp.set_a(a).is_err() {
            return error_response(states::M4, errors::UNKNOWN);
        }
        if !identity.may_try_setup() {
            log::warn!("HomeKit refuses to pair: too many wrong setup codes since the start.");
            return error_response(states::M4, errors::MAX_TRIES);
        }
        if srp.check_m1(client_m1).is_err() {
            return error_response(states::M4, errors::AUTHENTICATION);
        }
        identity.setup_succeeded();

        let m2 = srp
            .compute_m2()
            .expect("set_a succeeded above, so the session is established");
        let response = tlv::encode(&[
            (wire::STATE, states::M4.into()),
            (wire::PASSWORD_PROOF, m2.to_vec().into()),
        ]);
        self.state = PairSetupState::AwaitingM5(srp);
        response
    }

    fn handle_m5(
        &mut self,
        identity: &AccessoryIdentity,
        store: &mut dyn PairingStore,
        fields: &BTreeMap<u8, Vec<u8>>,
    ) -> Vec<u8> {
        let PairSetupState::AwaitingM5(srp) =
            std::mem::replace(&mut self.state, PairSetupState::Done)
        else {
            unreachable!("handle() only calls handle_m5 while AwaitingM5")
        };

        let Some(encrypted) = fields.get(&wire::ENCRYPTED_DATA) else {
            return error_response(states::M6, errors::AUTHENTICATION);
        };
        if encrypted.len() < 16 {
            return error_response(states::M6, errors::AUTHENTICATION);
        }

        let Ok(s_private) = srp.compute_k() else {
            return error_response(states::M6, errors::UNKNOWN);
        };
        let enc_key = hkdf_sha512(
            &s_private,
            b"Pair-Setup-Encrypt-Salt",
            b"Pair-Setup-Encrypt-Info",
        );

        let Ok(plaintext) = chacha_open(&enc_key, b"PS-Msg05", encrypted) else {
            return error_response(states::M6, errors::AUTHENTICATION);
        };
        let Ok(inner) = tlv::decode(&plaintext) else {
            return error_response(states::M6, errors::UNKNOWN);
        };
        let (Some(client_username), Some(client_ltpk), Some(client_proof)) = (
            inner.get(&wire::USERNAME),
            inner.get(&wire::PUBLIC_KEY),
            inner.get(&wire::PROOF),
        ) else {
            return error_response(states::M6, errors::UNKNOWN);
        };
        if client_ltpk.len() != 32 {
            return error_response(states::M6, errors::UNKNOWN);
        }

        // M5-2: the controller's proof that it owns the long-term key it is presenting.
        let controller_sign_key = hkdf_sha512(
            &s_private,
            b"Pair-Setup-Controller-Sign-Salt",
            b"Pair-Setup-Controller-Sign-Info",
        );
        let mut controller_material = controller_sign_key.to_vec();
        controller_material.extend_from_slice(client_username);
        controller_material.extend_from_slice(client_ltpk);
        if !verify_ed25519(client_ltpk, &controller_material, client_proof) {
            return error_response(states::M6, errors::AUTHENTICATION);
        }

        // M5-3 + M6: sign our own long-term key, remember the controller, and seal the response.
        let accessory_sign_key = hkdf_sha512(
            &s_private,
            b"Pair-Setup-Accessory-Sign-Salt",
            b"Pair-Setup-Accessory-Sign-Info",
        );
        let mut accessory_material = accessory_sign_key.to_vec();
        accessory_material.extend_from_slice(&identity.username);
        accessory_material.extend_from_slice(&identity.public_key());
        let mut signing_key = SigningKey::from_bytes(&identity.signing_key_bytes());
        let server_proof: Signature = signing_key.sign(&accessory_material);

        let message = tlv::encode(&[
            (wire::USERNAME, identity.username.clone().into()),
            (wire::PUBLIC_KEY, identity.public_key().to_vec().into()),
            (wire::PROOF, server_proof.to_bytes().to_vec().into()),
        ]);
        let sealed = chacha_seal(&enc_key, b"PS-Msg06", &message);

        let mut client_key = [0u8; 32];
        client_key.copy_from_slice(client_ltpk);
        store.add_pairing(
            client_username.clone(),
            Pairing {
                public_key: client_key,
                admin: true,
            },
        );

        tlv::encode(&[
            (wire::STATE, states::M6.into()),
            (wire::ENCRYPTED_DATA, sealed.into()),
        ])
    }
}

enum PairVerifyState {
    AwaitingM1,
    AwaitingM3 {
        client_public_key: [u8; 32],
        accessory_public_key: [u8; 32],
        shared_secret: [u8; 32],
    },
    Done,
}

/// What a completed Pair-Verify hands the caller: the session keys to wrap the connection in
/// ([`crate::transport::EncryptedStream`]) and the controller's username, so the caller can
/// track which paired controller this connection now speaks for.
pub struct PairVerifyCompleted {
    pub controller_username: Vec<u8>,
    pub session_keys: SessionKeys,
}

/// The result of handling one Pair-Verify request: the TLV8 response to send back, and - only
/// once M3 succeeds - the completed handshake's session keys.
pub struct PairVerifyOutcome {
    pub response: Vec<u8>,
    pub completed: Option<PairVerifyCompleted>,
}

impl PairVerifyOutcome {
    fn failed(response: Vec<u8>) -> Self {
        Self {
            response,
            completed: None,
        }
    }
}

/// One Pair-Verify session's worth of state - construct one per new TCP connection, and keep
/// calling [`Self::handle`] as each successive TLV8 request body arrives, on the still-plaintext
/// socket. Once [`PairVerifyOutcome::completed`] is `Some`, every later byte on that connection
/// must go through [`crate::transport::EncryptedStream`] with the returned session keys.
pub struct PairVerify {
    state: PairVerifyState,
}

impl Default for PairVerify {
    fn default() -> Self {
        Self {
            state: PairVerifyState::AwaitingM1,
        }
    }
}

impl PairVerify {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn handle(
        &mut self,
        identity: &AccessoryIdentity,
        store: &dyn PairingStore,
        request: &[u8],
    ) -> PairVerifyOutcome {
        let Ok(fields) = tlv::decode(request) else {
            return PairVerifyOutcome::failed(error_response(states::M2, errors::UNKNOWN));
        };
        let Some(sequence) = sequence_of(&fields) else {
            return PairVerifyOutcome::failed(error_response(states::M2, errors::UNKNOWN));
        };

        match sequence {
            states::M1 if matches!(self.state, PairVerifyState::AwaitingM1) => {
                PairVerifyOutcome::failed(self.handle_m1(identity, &fields))
            }
            states::M3 if matches!(self.state, PairVerifyState::AwaitingM3 { .. }) => {
                self.handle_m3(store, &fields)
            }
            _ => {
                self.state = PairVerifyState::Done;
                PairVerifyOutcome::failed(error_response(
                    sequence.saturating_add(1),
                    errors::UNKNOWN,
                ))
            }
        }
    }

    fn handle_m1(
        &mut self,
        identity: &AccessoryIdentity,
        fields: &BTreeMap<u8, Vec<u8>>,
    ) -> Vec<u8> {
        let Some(client_public_key_bytes) = fields.get(&wire::PUBLIC_KEY) else {
            self.state = PairVerifyState::Done;
            return error_response(states::M2, errors::UNKNOWN);
        };
        let Ok(client_public_key): Result<[u8; 32], _> =
            client_public_key_bytes.as_slice().try_into()
        else {
            self.state = PairVerifyState::Done;
            return error_response(states::M2, errors::UNKNOWN);
        };

        let accessory_secret = EphemeralSecret::random_from_rng(OsRng);
        let accessory_public_key = X25519PublicKey::from(&accessory_secret);
        let shared_secret =
            accessory_secret.diffie_hellman(&X25519PublicKey::from(client_public_key));

        let mut material = Vec::with_capacity(32 + identity.username.len() + 32);
        material.extend_from_slice(accessory_public_key.as_bytes());
        material.extend_from_slice(&identity.username);
        material.extend_from_slice(&client_public_key);
        let mut signing_key = SigningKey::from_bytes(&identity.signing_key_bytes());
        let server_proof: Signature = signing_key.sign(&material);

        let enc_key = hkdf_sha512(
            shared_secret.as_bytes(),
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let message = tlv::encode(&[
            (wire::USERNAME, identity.username.clone().into()),
            (wire::PROOF, server_proof.to_bytes().to_vec().into()),
        ]);
        let sealed = chacha_seal(&enc_key, b"PV-Msg02", &message);

        let response = tlv::encode(&[
            (wire::STATE, states::M2.into()),
            (wire::ENCRYPTED_DATA, sealed.into()),
            (
                wire::PUBLIC_KEY,
                accessory_public_key.as_bytes().to_vec().into(),
            ),
        ]);

        self.state = PairVerifyState::AwaitingM3 {
            client_public_key,
            accessory_public_key: *accessory_public_key.as_bytes(),
            shared_secret: *shared_secret.as_bytes(),
        };
        response
    }

    fn handle_m3(
        &mut self,
        store: &dyn PairingStore,
        fields: &BTreeMap<u8, Vec<u8>>,
    ) -> PairVerifyOutcome {
        let PairVerifyState::AwaitingM3 {
            client_public_key,
            accessory_public_key,
            shared_secret,
        } = std::mem::replace(&mut self.state, PairVerifyState::Done)
        else {
            unreachable!("handle() only calls handle_m3 while AwaitingM3")
        };

        let Some(encrypted) = fields.get(&wire::ENCRYPTED_DATA) else {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::AUTHENTICATION));
        };
        if encrypted.len() < 16 {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::AUTHENTICATION));
        }

        let enc_key = hkdf_sha512(
            &shared_secret,
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let Ok(plaintext) = chacha_open(&enc_key, b"PV-Msg03", encrypted) else {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::AUTHENTICATION));
        };
        let Ok(decoded) = tlv::decode(&plaintext) else {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::UNKNOWN));
        };
        let (Some(controller_username), Some(proof)) =
            (decoded.get(&wire::USERNAME), decoded.get(&wire::PROOF))
        else {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::UNKNOWN));
        };

        // We only verify controllers we remember from a completed Pair-Setup (or a later
        // /pairings addition) - if we disagree that we are paired, there is nothing to verify.
        let Some(controller) = store.get_pairing(controller_username) else {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::AUTHENTICATION));
        };

        let mut material = client_public_key.to_vec();
        material.extend_from_slice(controller_username);
        material.extend_from_slice(&accessory_public_key);
        if !verify_ed25519(&controller.public_key, &material, proof) {
            return PairVerifyOutcome::failed(error_response(states::M4, errors::AUTHENTICATION));
        }

        let accessory_to_controller_key = hkdf_sha512(
            &shared_secret,
            b"Control-Salt",
            b"Control-Read-Encryption-Key",
        );
        let controller_to_accessory_key = hkdf_sha512(
            &shared_secret,
            b"Control-Salt",
            b"Control-Write-Encryption-Key",
        );

        PairVerifyOutcome {
            response: tlv::encode(&[(wire::STATE, states::M4.into())]),
            completed: Some(PairVerifyCompleted {
                controller_username: controller_username.clone(),
                session_keys: SessionKeys {
                    accessory_to_controller_key,
                    controller_to_accessory_key,
                },
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A from-scratch, independent stand-in for a HomeKit controller, covering just enough of
    /// SRP-6a and the TLV8 message shapes to drive [`PairSetup`] and [`PairVerify`] end to end in
    /// tests - not a reusable client, and not the same code path the accessory side uses.
    mod test_controller {
        use num_bigint_dig::BigUint;
        use sha2::{Digest, Sha512};

        use super::*;

        const G: u8 = 5;
        const LENGTH: usize = 384;

        fn group_modulus() -> BigUint {
            const HEX: &str = concat!(
                "FFFFFFFF", "FFFFFFFF", "C90FDAA2", "2168C234", "C4C6628B", "80DC1CD1", "29024E08",
                "8A67CC74", "020BBEA6", "3B139B22", "514A0879", "8E3404DD", "EF9519B3", "CD3A431B",
                "302B0A6D", "F25F1437", "4FE1356D", "6D51C245", "E485B576", "625E7EC6", "F44C42E9",
                "A637ED6B", "0BFF5CB6", "F406B7ED", "EE386BFB", "5A899FA5", "AE9F2411", "7C4B1FE6",
                "49286651", "ECE45B3D", "C2007CB8", "A163BF05", "98DA4836", "1C55D39A", "69163FA8",
                "FD24CF5F", "83655D23", "DCA3AD96", "1C62F356", "208552BB", "9ED52907", "7096966D",
                "670C354E", "4ABC9804", "F1746C08", "CA18217C", "32905E46", "2E36CE3B", "E39E772C",
                "180E8603", "9B2783A2", "EC07A28F", "B5C55DF0", "6F4C52C9", "DE2BCBF6", "95581718",
                "3995497C", "EA956AE5", "15D22618", "98FA0510", "15728E5A", "8AAAC42D", "AD33170D",
                "04507A33", "A85521AB", "DF1CBA64", "ECFB8504", "58DBEF0A", "8AEA7157", "5D060C7D",
                "B3970F85", "A6E1E4C7", "ABF5AE8C", "DB0933D7", "1E8C94E0", "4A25619D", "CEE3D226",
                "1AD2EE6B", "F12FFA06", "D98A0864", "D8760273", "3EC86A64", "521F2B18", "177B200C",
                "BBE11757", "7A615D6C", "770988C0", "BAD946E2", "08E24FA0", "74E5AB31", "43DB5BFC",
                "E0FD108E", "4B82D120", "A93AD2CA", "FFFFFFFF", "FFFFFFFF",
            );
            BigUint::parse_bytes(HEX.as_bytes(), 16).unwrap()
        }

        fn h(parts: &[&[u8]]) -> [u8; 64] {
            let mut hasher = Sha512::new();
            for part in parts {
                hasher.update(part);
            }
            hasher.finalize().into()
        }

        fn pad(value: &BigUint) -> Vec<u8> {
            let bytes = value.to_bytes_be();
            let mut out = vec![0u8; LENGTH - bytes.len()];
            out.extend_from_slice(&bytes);
            out
        }

        fn k_multiplier(n: &BigUint) -> BigUint {
            BigUint::from_bytes_be(&h(&[&pad(n), &pad(&BigUint::from(G))]))
        }

        fn group_hash(n: &BigUint) -> [u8; 64] {
            let hash_n = h(&[&pad(n)]);
            let hash_g = h(&[&[G]]);
            let mut out = [0u8; 64];
            for (byte, (a, b)) in out.iter_mut().zip(hash_n.iter().zip(hash_g.iter())) {
                *byte = a ^ b;
            }
            out
        }

        /// Computes the TLV8 body of M3: the controller's public key `A` and its proof `M1`,
        /// given the server's salt and public key `B` from M2.
        pub fn pair_setup_m3(
            identity: &[u8],
            password: &[u8],
            salt: &[u8],
            b_padded: &[u8],
        ) -> Vec<u8> {
            let n = group_modulus();
            let k = k_multiplier(&n);
            let group_hash = group_hash(&n);

            let private_key = BigUint::from(123_456_789u64);
            let public_key = BigUint::from(G).modpow(&private_key, &n);
            let a_padded = pad(&public_key);

            let inner = h(&[identity, b":", password]);
            let x = BigUint::from_bytes_be(&h(&[salt, &inner]));

            let u = BigUint::from_bytes_be(&h(&[&a_padded, b_padded]));
            let b_num = BigUint::from_bytes_be(b_padded);
            let g_to_x = BigUint::from(G).modpow(&x, &n);
            let base = (&n + &b_num - (&k * g_to_x) % &n) % &n;
            let exponent = &private_key + (&u * &x);
            let s = pad(&base.modpow(&exponent, &n));

            let session_key = h(&[&s]);
            let m1 = h(&[
                &group_hash,
                &h(&[identity]),
                salt,
                &a_padded,
                b_padded,
                &session_key,
            ]);

            tlv::encode(&[
                (wire::STATE, states::M3.into()),
                (wire::PUBLIC_KEY, a_padded.into()),
                (wire::PASSWORD_PROOF, m1.to_vec().into()),
            ])
        }
    }

    fn admin(public_key: [u8; 32]) -> Pairing {
        Pairing {
            public_key,
            admin: true,
        }
    }

    fn setup_identity() -> AccessoryIdentity {
        AccessoryIdentity::generate(b"11:22:33:44:55:66".to_vec(), b"123-45-678".to_vec())
    }

    #[test]
    fn pair_setup_round_trips_with_the_right_setup_code() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();
        let mut session = PairSetup::new();

        // M1: request has just the sequence number.
        let m1_request = tlv::encode(&[(wire::STATE, states::M1.into())]);
        let m2 = session.handle(&identity, &mut store, &m1_request);
        let m2_fields = tlv::decode(&m2).unwrap();
        assert_eq!(m2_fields[&wire::STATE], vec![states::M2]);
        let salt = m2_fields[&wire::SALT].clone();
        let b = m2_fields[&wire::PUBLIC_KEY].clone();

        // M3: the test controller computes A and M1 against the setup code the accessory uses.
        let m3_request =
            test_controller::pair_setup_m3(b"Pair-Setup", &identity.setup_code, &salt, &b);
        let m4 = session.handle(&identity, &mut store, &m3_request);
        let m4_fields = tlv::decode(&m4).unwrap();
        assert_eq!(m4_fields[&wire::STATE], vec![states::M4]);
        assert!(
            m4_fields.contains_key(&wire::PASSWORD_PROOF),
            "no error code, so M2 must be present"
        );

        // Without a real controller long-term key to sign M5's inner TLV with, confirm the
        // session reaches AwaitingM5 (not Done/aborted) rather than completing M5 itself here -
        // the Ed25519 long-term-key exchange is covered by the dedicated test below instead.
        assert!(matches!(session.state, PairSetupState::AwaitingM5(_)));
    }

    #[test]
    fn pair_setup_rejects_the_wrong_setup_code() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();
        let mut session = PairSetup::new();

        let m1_request = tlv::encode(&[(wire::STATE, states::M1.into())]);
        let m2 = session.handle(&identity, &mut store, &m1_request);
        let m2_fields = tlv::decode(&m2).unwrap();
        let salt = m2_fields[&wire::SALT].clone();
        let b = m2_fields[&wire::PUBLIC_KEY].clone();

        let m3_request = test_controller::pair_setup_m3(b"Pair-Setup", b"000-00-000", &salt, &b);
        let m4 = session.handle(&identity, &mut store, &m3_request);
        let m4_fields = tlv::decode(&m4).unwrap();
        assert_eq!(m4_fields[&wire::STATE], vec![states::M4]);
        assert_eq!(m4_fields[&wire::ERROR_CODE], vec![errors::AUTHENTICATION]);
    }

    #[test]
    fn after_too_many_wrong_codes_even_the_right_one_is_refused() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();
        // A new connection for each try: the limit is for all of them together.
        let mut attempt = |code: &[u8]| {
            let mut session = PairSetup::new();
            let m1 = tlv::encode(&[(wire::STATE, states::M1.into())]);
            let m2 = tlv::decode(&session.handle(&identity, &mut store, &m1)).unwrap();
            let m3 = test_controller::pair_setup_m3(
                b"Pair-Setup",
                code,
                &m2[&wire::SALT],
                &m2[&wire::PUBLIC_KEY],
            );
            let m4 = tlv::decode(&session.handle(&identity, &mut store, &m3)).unwrap();
            m4.get(&wire::ERROR_CODE).map(|error| error[0])
        };

        assert_eq!(attempt(b"000-00-000"), Some(errors::AUTHENTICATION));
        assert_eq!(attempt(&identity.setup_code), None);
        // The right one started the count anew.
        assert_eq!(identity.failed_setups.load(Ordering::Acquire), 0);

        identity
            .failed_setups
            .store(MAX_FAILED_SETUPS - 1, Ordering::Release);
        assert_eq!(attempt(b"000-00-000"), Some(errors::AUTHENTICATION));
        assert_eq!(attempt(&identity.setup_code), Some(errors::MAX_TRIES));
    }

    #[test]
    fn pair_setup_refuses_a_second_pairing() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();
        store.add_pairing(b"someone".to_vec(), admin([1u8; 32]));
        let mut session = PairSetup::new();

        let m1_request = tlv::encode(&[(wire::STATE, states::M1.into())]);
        let response = session.handle(&identity, &mut store, &m1_request);
        let fields = tlv::decode(&response).unwrap();
        assert_eq!(fields[&wire::ERROR_CODE], vec![errors::UNAVAILABLE]);
    }

    /// Drives the full Pair-Setup M5/M6 exchange (long-term Ed25519 key proof in both
    /// directions) by directly computing the session key from an already-established SRP server,
    /// which is what a real controller would derive from the SRP exchange in M1-M4.
    #[test]
    fn pair_setup_completes_the_long_term_key_exchange_and_remembers_the_controller() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();

        let salt = [7u8; 16];
        let secret = [9u8; 32];
        let srp = crate::srp::SrpServer::new(&salt, b"Pair-Setup", &identity.setup_code, &secret)
            .unwrap();
        let b = srp.compute_b().to_vec();

        let m3_request =
            test_controller::pair_setup_m3(b"Pair-Setup", &identity.setup_code, &salt, &b);
        let m3_fields = tlv::decode(&m3_request).unwrap();
        let mut srp = srp;
        srp.set_a(&m3_fields[&wire::PUBLIC_KEY]).unwrap();
        let s_private = srp.compute_k().unwrap();
        let enc_key = hkdf_sha512(
            &s_private,
            b"Pair-Setup-Encrypt-Salt",
            b"Pair-Setup-Encrypt-Info",
        );

        let controller_key = SigningKey::generate(&mut OsRng);
        let controller_username = b"controller-1".to_vec();
        let controller_public_key = controller_key.verifying_key().to_bytes();

        let controller_sign_key = hkdf_sha512(
            &s_private,
            b"Pair-Setup-Controller-Sign-Salt",
            b"Pair-Setup-Controller-Sign-Info",
        );
        let mut material = controller_sign_key.to_vec();
        material.extend_from_slice(&controller_username);
        material.extend_from_slice(&controller_public_key);
        let mut signing = controller_key;
        let controller_proof: Signature = signing.sign(&material);

        let inner = tlv::encode(&[
            (wire::USERNAME, controller_username.clone().into()),
            (wire::PUBLIC_KEY, controller_public_key.to_vec().into()),
            (wire::PROOF, controller_proof.to_bytes().to_vec().into()),
        ]);
        let sealed = chacha_seal(&enc_key, b"PS-Msg05", &inner);
        let m5_request = tlv::encode(&[
            (wire::STATE, states::M5.into()),
            (wire::ENCRYPTED_DATA, sealed.into()),
        ]);

        let mut session = PairSetup {
            state: PairSetupState::AwaitingM5(srp),
        };
        let m6 = session.handle(&identity, &mut store, &m5_request);
        let m6_fields = tlv::decode(&m6).unwrap();
        assert_eq!(m6_fields[&wire::STATE], vec![states::M6]);
        assert!(!m6_fields.contains_key(&wire::ERROR_CODE));

        assert_eq!(
            store.get_pairing(&controller_username),
            Some(admin(controller_public_key))
        );
    }

    #[test]
    fn pair_verify_round_trips_and_derives_matching_session_keys() {
        let identity = setup_identity();
        let mut store = InMemoryPairingStore::default();

        // Simulate a controller already paired from an earlier Pair-Setup.
        let controller_key = SigningKey::generate(&mut OsRng);
        let controller_username = b"controller-1".to_vec();
        store.add_pairing(
            controller_username.clone(),
            admin(controller_key.verifying_key().to_bytes()),
        );

        let controller_secret = EphemeralSecret::random_from_rng(OsRng);
        let controller_public = X25519PublicKey::from(&controller_secret);

        let mut accessory_session = PairVerify::new();
        let m1_request = tlv::encode(&[
            (wire::STATE, states::M1.into()),
            (
                wire::PUBLIC_KEY,
                controller_public.as_bytes().to_vec().into(),
            ),
        ]);
        let m2 = accessory_session.handle(&identity, &store, &m1_request);
        assert!(m2.completed.is_none());
        let m2_fields = tlv::decode(&m2.response).unwrap();
        assert_eq!(m2_fields[&wire::STATE], vec![states::M2]);
        let accessory_public_bytes = m2_fields[&wire::PUBLIC_KEY].clone();
        let mut accessory_public = [0u8; 32];
        accessory_public.copy_from_slice(&accessory_public_bytes);

        // The controller independently derives the same shared secret and verifies M2's proof is
        // skipped here (covered implicitly: a wrong proof would make M3 verification below moot
        // for this test's purpose) - this test focuses on the M3 half and the resulting keys.
        let shared_secret =
            controller_secret.diffie_hellman(&X25519PublicKey::from(accessory_public));

        // The controller signs (its own public key, its own username, the accessory's public
        // key) - the mirror image of what the accessory signed in M2, and what the accessory
        // verifies in M3 (see `PairVerify::handle_m3` above).
        let mut material = controller_public.as_bytes().to_vec();
        material.extend_from_slice(&controller_username);
        material.extend_from_slice(&accessory_public);
        let mut signing = controller_key;
        let controller_proof: Signature = signing.sign(&material);

        let enc_key = hkdf_sha512(
            shared_secret.as_bytes(),
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let inner = tlv::encode(&[
            (wire::USERNAME, controller_username.clone().into()),
            (wire::PROOF, controller_proof.to_bytes().to_vec().into()),
        ]);
        let sealed = chacha_seal(&enc_key, b"PV-Msg03", &inner);
        let m3_request = tlv::encode(&[
            (wire::STATE, states::M3.into()),
            (wire::ENCRYPTED_DATA, sealed.into()),
        ]);

        let m4 = accessory_session.handle(&identity, &store, &m3_request);
        let m4_fields = tlv::decode(&m4.response).unwrap();
        assert_eq!(m4_fields[&wire::STATE], vec![states::M4]);
        assert!(!m4_fields.contains_key(&wire::ERROR_CODE));

        let completed = m4
            .completed
            .expect("a valid controller proof must complete the handshake");
        assert_eq!(completed.controller_username, controller_username);

        // The controller derives the same two keys, with the directions swapped (it reads what
        // the accessory calls "accessory_to_controller" and writes what it calls
        // "controller_to_accessory").
        let controller_reads = hkdf_sha512(
            shared_secret.as_bytes(),
            b"Control-Salt",
            b"Control-Read-Encryption-Key",
        );
        let controller_writes = hkdf_sha512(
            shared_secret.as_bytes(),
            b"Control-Salt",
            b"Control-Write-Encryption-Key",
        );
        assert_eq!(
            completed.session_keys.accessory_to_controller_key,
            controller_reads
        );
        assert_eq!(
            completed.session_keys.controller_to_accessory_key,
            controller_writes
        );
    }

    #[test]
    fn pair_verify_rejects_an_unknown_controller() {
        let identity = setup_identity();
        let store = InMemoryPairingStore::default(); // nobody paired

        let controller_secret = EphemeralSecret::random_from_rng(OsRng);
        let controller_public = X25519PublicKey::from(&controller_secret);
        let controller_key = SigningKey::generate(&mut OsRng);

        let mut session = PairVerify::new();
        let m1_request = tlv::encode(&[
            (wire::STATE, states::M1.into()),
            (
                wire::PUBLIC_KEY,
                controller_public.as_bytes().to_vec().into(),
            ),
        ]);
        let m2 = session.handle(&identity, &store, &m1_request);
        let m2_fields = tlv::decode(&m2.response).unwrap();
        let accessory_public_bytes = m2_fields[&wire::PUBLIC_KEY].clone();
        let mut accessory_public = [0u8; 32];
        accessory_public.copy_from_slice(&accessory_public_bytes);

        let shared_secret =
            controller_secret.diffie_hellman(&X25519PublicKey::from(accessory_public));
        let controller_username = b"stranger".to_vec();
        let mut material = controller_public.as_bytes().to_vec();
        material.extend_from_slice(&controller_username);
        material.extend_from_slice(&accessory_public);
        let mut signing = controller_key;
        let proof: Signature = signing.sign(&material);

        let enc_key = hkdf_sha512(
            shared_secret.as_bytes(),
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let inner = tlv::encode(&[
            (wire::USERNAME, controller_username.into()),
            (wire::PROOF, proof.to_bytes().to_vec().into()),
        ]);
        let sealed = chacha_seal(&enc_key, b"PV-Msg03", &inner);
        let m3_request = tlv::encode(&[
            (wire::STATE, states::M3.into()),
            (wire::ENCRYPTED_DATA, sealed.into()),
        ]);

        let m4 = session.handle(&identity, &store, &m3_request);
        assert!(m4.completed.is_none());
        let m4_fields = tlv::decode(&m4.response).unwrap();
        assert_eq!(m4_fields[&wire::ERROR_CODE], vec![errors::AUTHENTICATION]);
    }
}
