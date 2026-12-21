//! The real HAP accessory server: a TCP accept loop that runs Pair-Setup/Pair-Verify on a
//! connection's plaintext socket and then, exactly where HAP-NodeJS's `EventedHTTPServer` does
//! it, starts applying the record-layer framing from [`crate::transport`] - not at the moment
//! Pair-Verify finishes, but only once the controller's own first encrypted byte has arrived,
//! so the still-plaintext M4 response is never mistakenly encrypted.
//!
//! A hand-rolled HTTP/1.1 request/response loop, not `axum`/`hyper`, serves each connection:
//! splicing a framework's server machinery onto a stream that must silently switch from
//! plaintext to encrypted mid-connection is exactly the problem HAP-NodeJS solves with its own
//! small `EventedHTTPServer` rather than a general-purpose HTTP library, and the same reasoning
//! applies here.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use livisi_exposure::domain::{Command, DeviceId};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::device::{self, Kind, Reported, Shared, WriteError};
use crate::model::{AccessoriesResponse, Accessory, Characteristic, Perm};
use crate::pairing::{AccessoryIdentity, PairSetup, PairVerify, Pairing, PairingStore};
use crate::tlv;
use crate::transport::SessionKeys;

const TLV8: &str = "application/pairing+tlv8";
const HAP_JSON: &str = "application/hap+json";

/// The bridge itself; the devices come after it.
const BRIDGE_AID: u64 = 1;

/// Maximum plaintext bytes per record-layer frame - same limit as [`crate::transport`].
const MAX_FRAME_PLAINTEXT: usize = 0x400;
const TAG_LEN: usize = 16;
const LENGTH_PREFIX_LEN: usize = 2;

fn nonce_for(counter: u64) -> Nonce {
    let mut nonce = [0u8; 12];
    nonce[4..].copy_from_slice(&counter.to_le_bytes());
    *Nonce::from_slice(&nonce)
}

/// Wraps a connection's TCP socket so that, once the shared `keys` slot is filled in (by the
/// HAP request handler, right after Pair-Verify's M3 succeeds), bytes are transparently framed
/// per HAP's record layer - but, mirroring HAP-NodeJS's own gating exactly, only once *this
/// connection has decrypted at least one incoming frame*. Until then, both directions stay
/// plaintext, which is what lets the still-in-flight M4 response go out unencrypted even though
/// the keys were already installed before it was written.
pub struct HapConnection<S> {
    inner: S,
    keys: Arc<Mutex<Option<SessionKeys>>>,
    ciphers: Option<(ChaCha20Poly1305, ChaCha20Poly1305)>,
    read_counter: u64,
    write_counter: u64,
    decrypted: Vec<u8>,
    pending: Vec<u8>,
    write_buf: Vec<u8>,
    write_pos: usize,
}

impl<S> HapConnection<S> {
    pub fn new(inner: S, keys: Arc<Mutex<Option<SessionKeys>>>) -> Self {
        Self {
            inner,
            keys,
            ciphers: None,
            read_counter: 0,
            write_counter: 0,
            decrypted: Vec::new(),
            pending: Vec::new(),
            write_buf: Vec::new(),
            write_pos: 0,
        }
    }

    /// Caches the two ChaCha20-Poly1305 ciphers the first time the shared slot is observed
    /// filled in; returns whether ciphers are available (cached already, or just installed).
    fn ensure_ciphers(&mut self) -> bool {
        if self.ciphers.is_some() {
            return true;
        }
        let keys = *self.keys.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(keys) = keys {
            self.ciphers = Some((
                ChaCha20Poly1305::new(Key::from_slice(&keys.accessory_to_controller_key)),
                ChaCha20Poly1305::new(Key::from_slice(&keys.controller_to_accessory_key)),
            ));
            true
        } else {
            false
        }
    }

    fn encrypt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let (accessory_to_controller, _) = self
            .ciphers
            .as_ref()
            .expect("ensure_ciphers was called first");
        let mut out = Vec::with_capacity(plaintext.len() + 32);
        for chunk in plaintext.chunks(MAX_FRAME_PLAINTEXT) {
            let len_bytes = (chunk.len() as u16).to_le_bytes();
            let nonce = nonce_for(self.write_counter);
            self.write_counter += 1;
            let sealed = accessory_to_controller
                .encrypt(
                    &nonce,
                    Payload {
                        msg: chunk,
                        aad: &len_bytes,
                    },
                )
                .expect("ChaCha20-Poly1305 encryption with a valid key cannot fail");
            out.extend_from_slice(&len_bytes);
            out.extend_from_slice(&sealed);
        }
        out
    }

    fn drain_pending(&mut self) -> std::io::Result<()> {
        let (_, controller_to_accessory) = self
            .ciphers
            .as_ref()
            .expect("ensure_ciphers was called first");
        let mut offset = 0usize;
        let total = self.pending.len();
        loop {
            if total - offset < LENGTH_PREFIX_LEN {
                break;
            }
            let len_bytes = [self.pending[offset], self.pending[offset + 1]];
            let frame_len = u16::from_le_bytes(len_bytes) as usize;
            let available = total.saturating_sub(offset + LENGTH_PREFIX_LEN + TAG_LEN);
            if frame_len > available {
                break;
            }
            let ciphertext_start = offset + LENGTH_PREFIX_LEN;
            let ciphertext_end = ciphertext_start + frame_len + TAG_LEN;
            let nonce = nonce_for(self.read_counter);
            self.read_counter += 1;
            let plaintext = controller_to_accessory
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &self.pending[ciphertext_start..ciphertext_end],
                        aad: &len_bytes,
                    },
                )
                .map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "HAP record-layer frame failed to decrypt or authenticate",
                    )
                })?;
            self.decrypted.extend_from_slice(&plaintext);
            offset = ciphertext_end;
        }
        self.pending.drain(0..offset);
        Ok(())
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for HapConnection<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        loop {
            if !self.decrypted.is_empty() {
                let n = std::cmp::min(buf.remaining(), self.decrypted.len());
                buf.put_slice(&self.decrypted[..n]);
                self.decrypted.drain(0..n);
                return Poll::Ready(Ok(()));
            }

            let mut raw = [0u8; 4096];
            let mut raw_buf = ReadBuf::new(&mut raw);
            match Pin::new(&mut self.inner).poll_read(cx, &mut raw_buf) {
                Poll::Ready(Ok(())) => {
                    let filled = raw_buf.filled().len();
                    if filled == 0 {
                        if self.pending.is_empty() {
                            return Poll::Ready(Ok(()));
                        }
                        return Poll::Ready(Err(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "connection closed with an incomplete HAP record-layer frame",
                        )));
                    }
                    if self.ensure_ciphers() {
                        self.pending.extend_from_slice(raw_buf.filled());
                        self.drain_pending()?;
                    } else {
                        self.decrypted.extend_from_slice(raw_buf.filled());
                    }
                }
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for HapConnection<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.write_pos >= self.write_buf.len() {
            let has_keys = self.ensure_ciphers();
            // The write-side gate HAP-NodeJS's `encrypt()` uses: only start encrypting once this
            // connection has *received* at least one encrypted frame from the controller - this
            // is what keeps the still-in-flight Pair-Verify M4 response plaintext even though the
            // keys were installed (by the request handler) before that response was written.
            self.write_buf = if has_keys && self.read_counter > 0 {
                self.encrypt(buf)
            } else {
                buf.to_vec()
            };
            self.write_pos = 0;
        }
        match self.as_mut().poll_flush(cx) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(buf.len())),
            Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
            Poll::Pending => Poll::Pending,
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        while self.write_pos < self.write_buf.len() {
            let this = &mut *self;
            match Pin::new(&mut this.inner).poll_write(cx, &this.write_buf[this.write_pos..]) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "failed to write a whole HAP response",
                    )));
                }
                Poll::Ready(Ok(n)) => self.write_pos += n,
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                Poll::Pending => return Poll::Pending,
            }
        }
        self.write_buf.clear();
        self.write_pos = 0;
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

/// One device bridged into this HAP accessory server.
pub struct AccessoryEntry {
    pub aid: u64,
    pub id: DeviceId,
    pub name: String,
    pub kind: Kind,
    pub shared: Arc<Shared>,
    pub commands: UnboundedSender<Command>,
}

/// Every accessory this server exposes: the bridge itself (`aid` 1) plus one entry per bridged
/// device, and the characteristic read/write logic `GET`/`PUT /characteristics` need.
pub struct Registry {
    bridge_name: String,
    entries: Vec<AccessoryEntry>,
    /// Wakes every connection, which then looks for itself what is new for it.
    wake: watch::Sender<()>,
}

impl Registry {
    pub fn new(bridge_name: String, entries: Vec<AccessoryEntry>) -> Self {
        Self {
            bridge_name,
            entries,
            wake: watch::Sender::new(()),
        }
    }

    /// Takes over what the home reports about a device and tells the subscribed controllers.
    pub fn update(&self, id: &DeviceId, reported: Reported, reachable: bool) {
        if let Some(entry) = self.entries.iter().find(|entry| &entry.id == id) {
            entry.shared.update(reported, reachable);
            self.wake.send_replace(());
        }
    }

    fn accessory(&self, aid: u64) -> Option<Accessory> {
        if aid == BRIDGE_AID {
            return Some(device::build_bridge_accessory(aid, &self.bridge_name));
        }
        self.entries
            .iter()
            .find(|entry| entry.aid == aid)
            .map(|entry| {
                device::build_accessory(
                    entry.aid,
                    &entry.name,
                    entry.kind,
                    &entry.shared.reported(),
                )
            })
    }

    pub fn accessories_response(&self) -> AccessoriesResponse {
        let aids = std::iter::once(BRIDGE_AID).chain(self.entries.iter().map(|entry| entry.aid));
        AccessoriesResponse::new(aids.filter_map(|aid| self.accessory(aid)).collect())
    }

    fn characteristic(&self, aid: u64, iid: u64) -> Option<Characteristic> {
        self.accessory(aid)?
            .services
            .into_iter()
            .flat_map(|service| service.characteristics)
            .find(|characteristic| characteristic.iid == iid)
    }

    /// Whether `iid` is something the home reports about a device it cannot reach right now. What
    /// was last known about it may be long out of date. Its name and the like stay true.
    fn is_out_of_reach(&self, aid: u64, iid: u64) -> bool {
        self.entries.iter().any(|entry| {
            entry.aid == aid
                && !entry.shared.reachable()
                && device::trait_at(entry.kind, iid).is_some()
        })
    }

    /// The current value, or the HAP status that says why there is none.
    fn read(&self, aid: u64, iid: u64) -> Result<Value, i32> {
        if self.is_out_of_reach(aid, iid) {
            return Err(STATUS_COMMUNICATION_FAILURE);
        }
        self.characteristic(aid, iid)
            .ok_or(STATUS_RESOURCE_DOES_NOT_EXIST)?
            .value
            .ok_or(STATUS_WRITE_ONLY)
    }

    /// Hands a written value on to the home, or gives the HAP status that says why not.
    fn write(&self, aid: u64, iid: u64, value: &Value) -> Result<(), i32> {
        self.characteristic(aid, iid)
            .ok_or(STATUS_RESOURCE_DOES_NOT_EXIST)?;
        if iid == device::IDENTIFY_IID {
            log::info!("A HomeKit controller asked accessory {aid} to identify itself.");
            return Ok(());
        }
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.aid == aid)
            .ok_or(STATUS_READ_ONLY)?;
        let trait_ = device::trait_at(entry.kind, iid).ok_or(STATUS_READ_ONLY)?;
        match device::command_for_write(entry.kind, trait_, value) {
            Ok(None) => Ok(()),
            // Only a server that is being replaced has nobody left to take the command.
            Ok(Some(command)) => entry
                .commands
                .send(command)
                .map_err(|_| STATUS_COMMUNICATION_FAILURE),
            Err(WriteError::ReadOnly) => Err(STATUS_READ_ONLY),
            Err(WriteError::InvalidValue) => Err(STATUS_INVALID_VALUE),
        }
    }
}

/// What a connection wants events for, `(aid, iid)`, each with the value it was last told.
type Subscriptions = HashMap<(u64, u64), Value>;

/// Starts or ends the events for one characteristic.
fn subscribe(
    registry: &Registry,
    subscriptions: &mut Subscriptions,
    key: (u64, u64),
    on: bool,
) -> Result<(), i32> {
    let characteristic = registry
        .characteristic(key.0, key.1)
        .ok_or(STATUS_RESOURCE_DOES_NOT_EXIST)?;
    if !characteristic.perms.contains(&Perm::Notify) {
        return Err(STATUS_NOTIFICATION_NOT_SUPPORTED);
    }
    if on {
        subscriptions.insert(key, characteristic.value.unwrap_or_default());
    } else {
        subscriptions.remove(&key);
    }
    Ok(())
}

/// The body of the event for everything that changed since the connection was last told, or
/// `None` when that is nothing.
fn news(registry: &Registry, subscriptions: &mut Subscriptions) -> Option<Vec<u8>> {
    let mut changed = Vec::new();
    for (&(aid, iid), told) in subscriptions.iter_mut() {
        match registry.read(aid, iid) {
            Ok(value) if value != *told => {
                changed.push(json!({"aid": aid, "iid": iid, "value": value}));
                *told = value;
            }
            Ok(_) => {}
            // An event cannot say that there is no value. But once there is one again it is news,
            // even if it is the same as before: the controller may have found out meanwhile.
            Err(_) => *told = Value::Null,
        }
    }
    (!changed.is_empty())
        .then(|| serde_json::to_vec(&json!({"characteristics": changed})).unwrap_or_default())
}

/// `TLVErrorCode`/`PairingStates`/the `/pairings` body's fields, confirmed against
/// `homebridge/HAP-NodeJS`'s `src/lib/HAPServer.ts` - duplicated here (rather than exported from
/// [`crate::pairing`]) because only this handful of constants is needed outside that module.
mod pairings_wire {
    pub const METHOD: u8 = 0x00;
    pub const IDENTIFIER: u8 = 0x01;
    pub const PUBLIC_KEY: u8 = 0x03;
    pub const STATE: u8 = 0x06;
    pub const ERROR_CODE: u8 = 0x07;
    pub const PERMISSIONS: u8 = 0x0B;
    pub const SEPARATOR: u8 = 0xFF;
    pub const M2: u8 = 2;
    pub const ADD_PAIRING: u8 = 3;
    pub const REMOVE_PAIRING: u8 = 4;
    pub const LIST_PAIRINGS: u8 = 5;
    pub const ERROR_UNKNOWN: u8 = 1;
    pub const ERROR_AUTHENTICATION: u8 = 2;
}

/// Handles `POST /pairings`: adding, removing or listing the controllers that may use this
/// accessory. Only an admin (`controller` is who is asking) may do any of it.
fn handle_pairings(store: &mut dyn PairingStore, controller: &[u8], body: &[u8]) -> Vec<u8> {
    use pairings_wire as wire;
    let error = |code: u8| {
        tlv::encode(&[
            (wire::STATE, wire::M2.into()),
            (wire::ERROR_CODE, code.into()),
        ])
    };
    if !store
        .get_pairing(controller)
        .is_some_and(|pairing| pairing.admin)
    {
        return error(wire::ERROR_AUTHENTICATION);
    }
    let Ok(fields) = tlv::decode(body) else {
        return error(wire::ERROR_UNKNOWN);
    };
    let Some(&method) = fields.get(&wire::METHOD).and_then(|value| value.first()) else {
        return error(wire::ERROR_UNKNOWN);
    };
    match method {
        wire::ADD_PAIRING => {
            let (Some(identifier), Some(public_key)) =
                (fields.get(&wire::IDENTIFIER), fields.get(&wire::PUBLIC_KEY))
            else {
                return error(wire::ERROR_UNKNOWN);
            };
            let Ok(key): Result<[u8; 32], _> = public_key.as_slice().try_into() else {
                return error(wire::ERROR_UNKNOWN);
            };
            // A known controller may change its permissions this way, but never its key.
            if store
                .get_pairing(identifier)
                .is_some_and(|known| known.public_key != key)
            {
                return error(wire::ERROR_UNKNOWN);
            }
            let admin = fields
                .get(&wire::PERMISSIONS)
                .and_then(|value| value.first())
                .is_some_and(|permissions| permissions & 1 == 1);
            store.add_pairing(
                identifier.clone(),
                Pairing {
                    public_key: key,
                    admin,
                },
            );
            tlv::encode(&[(wire::STATE, wire::M2.into())])
        }
        wire::REMOVE_PAIRING => {
            let Some(identifier) = fields.get(&wire::IDENTIFIER) else {
                return error(wire::ERROR_UNKNOWN);
            };
            store.remove_pairing(identifier);
            tlv::encode(&[(wire::STATE, wire::M2.into())])
        }
        wire::LIST_PAIRINGS => {
            let mut out = tlv::encode(&[(wire::STATE, wire::M2.into())]);
            for (index, (identifier, pairing)) in store.pairings().into_iter().enumerate() {
                if index > 0 {
                    out.extend_from_slice(&[wire::SEPARATOR, 0]);
                }
                out.extend(tlv::encode(&[
                    (wire::IDENTIFIER, identifier.into()),
                    (wire::PUBLIC_KEY, pairing.public_key.to_vec().into()),
                    (wire::PERMISSIONS, u8::from(pairing.admin).into()),
                ]));
            }
            out
        }
        _ => error(wire::ERROR_UNKNOWN),
    }
}

/// HAP's "resource does not exist" status.
const STATUS_RESOURCE_DOES_NOT_EXIST: i32 = -70409;
const STATUS_COMMUNICATION_FAILURE: i32 = -70402;
const STATUS_READ_ONLY: i32 = -70404;
const STATUS_WRITE_ONLY: i32 = -70405;
const STATUS_NOTIFICATION_NOT_SUPPORTED: i32 = -70406;
const STATUS_INVALID_VALUE: i32 = -70410;
/// HAP's generic "insufficient privileges" status, used both at the HTTP level (470) and inside
/// a JSON body for a request this connection is not authenticated to make.
const STATUS_INSUFFICIENT_PRIVILEGES: i32 = -70401;

fn handle_get_characteristics(query: &str, registry: &Registry) -> (u16, Vec<u8>) {
    let Some(ids) = query.split('&').find_map(|part| part.strip_prefix("id=")) else {
        return (
            400,
            serde_json::to_vec(&json!({"status": STATUS_RESOURCE_DOES_NOT_EXIST}))
                .unwrap_or_default(),
        );
    };
    let mut results = Vec::new();
    let mut any_error = false;
    for pair in ids.split(',') {
        let parsed = pair
            .split_once('.')
            .and_then(|(aid, iid)| Some((aid.parse::<u64>().ok()?, iid.parse::<u64>().ok()?)));
        let Some((aid, iid)) = parsed else {
            any_error = true;
            results.push(json!({"status": STATUS_RESOURCE_DOES_NOT_EXIST}));
            continue;
        };
        match registry.read(aid, iid) {
            // With one failed item, HAP wants a status on every item.
            Ok(value) => {
                results.push(json!({"aid": aid, "iid": iid, "value": value, "status": 0}));
            }
            Err(status) => {
                any_error = true;
                results.push(json!({"aid": aid, "iid": iid, "status": status}));
            }
        }
    }
    if !any_error {
        for result in results.iter_mut().filter_map(Value::as_object_mut) {
            result.remove("status");
        }
    }
    let status = if any_error { 207 } else { 200 };
    (
        status,
        serde_json::to_vec(&json!({"characteristics": results})).unwrap_or_default(),
    )
}

/// One item of a `PUT /characteristics`: it subscribes (`ev`), writes (`value`), or both.
fn put_characteristic(
    item: &Value,
    registry: &Registry,
    subscriptions: &mut Subscriptions,
) -> Result<(), i32> {
    let number = |key: &str| item.get(key).and_then(Value::as_u64);
    let (Some(aid), Some(iid)) = (number("aid"), number("iid")) else {
        return Err(STATUS_RESOURCE_DOES_NOT_EXIST);
    };
    let (ev, value) = (item.get("ev"), item.get("value"));
    if ev.is_none() && value.is_none() {
        return Err(STATUS_INVALID_VALUE);
    }
    if let Some(ev) = ev {
        let on = device::as_bool(ev).ok_or(STATUS_INVALID_VALUE)?;
        subscribe(registry, subscriptions, (aid, iid), on)?;
    }
    value.map_or(Ok(()), |value| registry.write(aid, iid, value))
}

fn handle_put_characteristics(
    body: &[u8],
    registry: &Registry,
    subscriptions: &mut Subscriptions,
) -> (u16, Vec<u8>) {
    let Ok(parsed) = serde_json::from_slice::<Value>(body) else {
        return (
            400,
            serde_json::to_vec(&json!({"status": STATUS_RESOURCE_DOES_NOT_EXIST}))
                .unwrap_or_default(),
        );
    };
    let items = parsed
        .get("characteristics")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut results = Vec::new();
    let mut any_error = false;
    for item in &items {
        let status = put_characteristic(item, registry, subscriptions)
            .err()
            .unwrap_or(0);
        any_error |= status != 0;
        results.push(json!({"aid": item.get("aid"), "iid": item.get("iid"), "status": status}));
    }
    if any_error {
        (
            207,
            serde_json::to_vec(&json!({"characteristics": results})).unwrap_or_default(),
        )
    } else {
        (204, Vec::new())
    }
}

fn insufficient_privileges() -> (u16, &'static str, Vec<u8>) {
    (
        470,
        HAP_JSON,
        serde_json::to_vec(&json!({"status": STATUS_INSUFFICIENT_PRIVILEGES})).unwrap_or_default(),
    )
}

/// Dispatches one already-parsed HTTP request to the right HAP endpoint. `controller` is this
/// *connection's* own state (who it is, known once its Pair-Verify succeeds) - a fresh connection
/// starts unauthenticated even if another connection has long since paired.
#[allow(clippy::too_many_arguments)]
fn dispatch(
    method: &str,
    path: &str,
    body: &[u8],
    identity: &AccessoryIdentity,
    pairing_store: &Mutex<dyn PairingStore>,
    registry: &Registry,
    pair_setup: &mut PairSetup,
    pair_verify: &mut PairVerify,
    keys: &Arc<Mutex<Option<SessionKeys>>>,
    controller: &mut Option<Vec<u8>>,
    subscriptions: &mut Subscriptions,
) -> (u16, &'static str, Vec<u8>) {
    let (path_only, query) = path.split_once('?').unwrap_or((path, ""));
    match (method, path_only) {
        ("POST", "/pair-setup") => {
            let mut store = pairing_store.lock().unwrap_or_else(PoisonError::into_inner);
            (200, TLV8, pair_setup.handle(identity, &mut *store, body))
        }
        ("POST", "/pair-verify") => {
            let outcome = {
                let store = pairing_store.lock().unwrap_or_else(PoisonError::into_inner);
                pair_verify.handle(identity, &*store, body)
            };
            if let Some(completed) = outcome.completed {
                *keys.lock().unwrap_or_else(PoisonError::into_inner) = Some(completed.session_keys);
                *controller = Some(completed.controller_username);
            }
            (200, TLV8, outcome.response)
        }
        ("POST", "/pairings") => {
            let Some(controller) = controller else {
                return insufficient_privileges();
            };
            let response = {
                let mut store = pairing_store.lock().unwrap_or_else(PoisonError::into_inner);
                handle_pairings(&mut *store, controller, body)
            };
            // Whoever is no longer paired has to go.
            registry.wake.send_replace(());
            (200, TLV8, response)
        }
        ("GET", "/accessories") if controller.is_some() => (
            200,
            HAP_JSON,
            serde_json::to_vec(&registry.accessories_response()).unwrap_or_default(),
        ),
        ("GET", "/accessories") => insufficient_privileges(),
        ("GET", "/characteristics") if controller.is_some() => {
            let (status, body) = handle_get_characteristics(query, registry);
            (status, HAP_JSON, body)
        }
        ("GET", "/characteristics") => insufficient_privileges(),
        ("PUT", "/characteristics") if controller.is_some() => {
            let (status, body) = handle_put_characteristics(body, registry, subscriptions);
            (status, HAP_JSON, body)
        }
        ("PUT", "/characteristics") => insufficient_privileges(),
        ("POST", "/identify") => {
            let store = pairing_store.lock().unwrap_or_else(PoisonError::into_inner);
            if store.is_paired() {
                (
                    400,
                    HAP_JSON,
                    serde_json::to_vec(&json!({"status": STATUS_INSUFFICIENT_PRIVILEGES}))
                        .unwrap_or_default(),
                )
            } else {
                log::info!("A HomeKit controller asked the bridge to identify itself.");
                (204, HAP_JSON, Vec::new())
            }
        }
        _ => (404, HAP_JSON, b"{}".to_vec()),
    }
}

/// No controller sends more, headers included; whoever does is cut off instead of filling the
/// memory.
const MAX_REQUEST: usize = 64 * 1024;

struct ParsedRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

/// Reads successive HTTP/1.1 requests off a connection, carrying any bytes read past the end of
/// one request (the start of the next) over to the next call.
struct RequestReader {
    leftover: Vec<u8>,
}

impl RequestReader {
    fn new() -> Self {
        Self {
            leftover: Vec::new(),
        }
    }

    fn try_parse(&mut self) -> std::io::Result<Option<ParsedRequest>> {
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut request = httparse::Request::new(&mut headers);
        let status = request.parse(&self.leftover).map_err(|error| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
        })?;
        let too_large =
            || std::io::Error::new(std::io::ErrorKind::InvalidData, "the request is too large");
        let httparse::Status::Complete(header_len) = status else {
            return if self.leftover.len() > MAX_REQUEST {
                Err(too_large())
            } else {
                Ok(None)
            };
        };
        let content_length = request
            .headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case("content-length"))
            .and_then(|header| std::str::from_utf8(header.value).ok())
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let total = header_len
            .checked_add(content_length)
            .filter(|total| *total <= MAX_REQUEST)
            .ok_or_else(too_large)?;
        if self.leftover.len() < total {
            return Ok(None);
        }
        let parsed = ParsedRequest {
            method: request.method.unwrap_or("GET").to_owned(),
            path: request.path.unwrap_or("/").to_owned(),
            body: self.leftover[header_len..total].to_vec(),
        };
        self.leftover.drain(0..total);
        Ok(Some(parsed))
    }

    async fn next<S: AsyncRead + Unpin>(
        &mut self,
        io: &mut S,
    ) -> std::io::Result<Option<ParsedRequest>> {
        loop {
            if let Some(parsed) = self.try_parse()? {
                return Ok(Some(parsed));
            }
            let mut buf = [0u8; 4096];
            let n = io.read(&mut buf).await?;
            if n == 0 {
                if self.leftover.is_empty() {
                    return Ok(None);
                }
                return Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "connection closed mid-request",
                ));
            }
            self.leftover.extend_from_slice(&buf[..n]);
        }
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        207 => "Multi-Status",
        400 => "Bad Request",
        404 => "Not Found",
        470 => "Connection Authorization Required",
        _ => "Error",
    }
}

/// Tells a controller about changes it subscribed to: a message of HAP's own, in the shape of an
/// HTTP response nobody asked for.
async fn write_event<S: AsyncWrite + Unpin>(io: &mut S, body: &[u8]) -> std::io::Result<()> {
    let mut out = format!(
        "EVENT/1.0 200 OK\r\nContent-Type: {HAP_JSON}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    io.write_all(&out).await?;
    io.flush().await
}

async fn write_response<S: AsyncWrite + Unpin>(
    io: &mut S,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n",
        reason_phrase(status),
        body.len()
    );
    let mut out = head.into_bytes();
    out.extend_from_slice(body);
    io.write_all(&out).await?;
    io.flush().await
}

/// Serves one already-accepted connection until it closes, a request cannot be parsed or its
/// controller is no longer paired.
pub async fn serve_connection(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    identity: Arc<AccessoryIdentity>,
    pairing_store: Arc<Mutex<dyn PairingStore>>,
    registry: Arc<Registry>,
) {
    let keys = Arc::new(Mutex::new(None));
    let mut conn = HapConnection::new(stream, keys.clone());
    let mut reader = RequestReader::new();
    let mut pair_setup = PairSetup::new();
    let mut pair_verify = PairVerify::new();
    let mut controller = None;
    let mut subscriptions = Subscriptions::new();
    let mut wake = registry.wake.subscribe();

    loop {
        // Both are safe to drop halfway: what was read so far stays in `conn` and `reader`.
        let request = tokio::select! {
            request = reader.next(&mut conn) => Some(request),
            _ = wake.changed() => None,
        };
        let request = match request {
            Some(Ok(Some(request))) => request,
            Some(Ok(None)) => return,
            Some(Err(error)) => {
                log::debug!("A HomeKit connection ended: {error}");
                return;
            }
            None => {
                let still_paired = controller.as_ref().is_none_or(|name: &Vec<u8>| {
                    let store = pairing_store.lock().unwrap_or_else(PoisonError::into_inner);
                    store.get_pairing(name).is_some()
                });
                if !still_paired {
                    return;
                }
                if let Some(event) = news(&registry, &mut subscriptions)
                    && let Err(error) = write_event(&mut conn, &event).await
                {
                    log::debug!("A HomeKit connection ended while writing an event: {error}");
                    return;
                }
                continue;
            }
        };
        let (status, content_type, body) = dispatch(
            &request.method,
            &request.path,
            &request.body,
            identity.as_ref(),
            pairing_store.as_ref(),
            registry.as_ref(),
            &mut pair_setup,
            &mut pair_verify,
            &keys,
            &mut controller,
            &mut subscriptions,
        );
        if let Err(error) = write_response(&mut conn, status, content_type, &body).await {
            log::debug!("A HomeKit connection ended while writing a response: {error}");
            return;
        }
    }
}

/// Accepts connections on `listener` forever, serving each on a task of its own. Intended to be
/// run as one `tokio` task and aborted (not asked to shut down cooperatively) when the device
/// selection changes, the same way `livisi-matter`'s own background tasks are stopped. That also
/// ends its connections: they would go on showing the devices of before.
pub async fn accept_loop(
    listener: TcpListener,
    identity: Arc<AccessoryIdentity>,
    pairing_store: Arc<Mutex<dyn PairingStore>>,
    registry: Arc<Registry>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _addr)) => {
                    connections.spawn(serve_connection(
                        stream,
                        identity.clone(),
                        pairing_store.clone(),
                        registry.clone(),
                    ));
                }
                Err(error) => log::warn!("Could not accept a HomeKit connection: {error}"),
            },
            Some(_) = connections.join_next() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::SigningKey;
    use ed25519_dalek::ed25519::signature::SignerMut;
    use rand::rngs::OsRng;
    use tokio::sync::mpsc;

    use super::*;
    use crate::pairing::InMemoryPairingStore;

    fn identity() -> AccessoryIdentity {
        AccessoryIdentity::generate(b"11:22:33:44:55:66".to_vec(), b"123-45-678".to_vec())
    }

    #[tokio::test]
    async fn a_request_that_is_too_large_is_cut_off() {
        let endless_header = [b"GET / HTTP/1.1\r\nX: ".to_vec(), vec![b'a'; MAX_REQUEST]].concat();
        let huge_body = format!(
            "POST /pair-setup HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            usize::MAX
        );
        for request in [endless_header, huge_body.into_bytes()] {
            let error = RequestReader::new()
                .next(&mut std::io::Cursor::new(request))
                .await
                .err()
                .expect("refused");
            assert_eq!(error.to_string(), "the request is too large");
        }

        let largest = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", 60_000);
        let request = [largest.into_bytes(), vec![b'a'; 60_000]].concat();
        let parsed = RequestReader::new()
            .next(&mut std::io::Cursor::new(request))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(parsed.body.len(), 60_000);
    }

    #[tokio::test]
    async fn an_unauthenticated_connection_cannot_read_accessories() {
        let (mut client, server) = tokio::io::duplex(4096);
        let registry = Arc::new(Registry::new("Bridge".to_owned(), Vec::new()));
        let store: Arc<Mutex<dyn PairingStore>> =
            Arc::new(Mutex::new(InMemoryPairingStore::default()));
        let identity = Arc::new(identity());
        tokio::spawn(serve_connection(server, identity, store, registry));

        client
            .write_all(b"GET /accessories HTTP/1.1\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let mut buf = [0u8; 4096];
        let n = client.read(&mut buf).await.unwrap();
        let response = String::from_utf8_lossy(&buf[..n]);
        assert!(response.starts_with("HTTP/1.1 470"), "{response}");
    }

    #[tokio::test]
    async fn a_malformed_characteristics_query_is_reported_per_item_not_as_a_crash() {
        let registry = Registry::new("Bridge".to_owned(), Vec::new());
        let (status, body) = handle_get_characteristics("id=not-a-pair", &registry);
        assert_eq!(status, 207);
        let parsed: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            parsed["characteristics"][0]["status"],
            json!(STATUS_RESOURCE_DOES_NOT_EXIST)
        );
    }

    /// Drives a full connection over the real wire: an unauthenticated read is refused, then a
    /// Pair-Verify handshake (against a controller already remembered in the pairing store, as
    /// if an earlier Pair-Setup had completed) is carried out with real HTTP/1.1 request/response
    /// bytes, and finally a `GET /accessories` is sent *encrypted*, proving both that the M4
    /// response was not wrongly encrypted and that encryption switches on correctly afterwards.
    #[tokio::test]
    async fn a_verified_connection_switches_to_encrypted_framing_after_its_first_encrypted_request()
    {
        let (mut client, server) = tokio::io::duplex(16 * 1024);
        let entry_commands = mpsc::unbounded_channel().0;
        let shared = Arc::new(Shared::default());
        shared.update(
            device::Reported {
                on: Some(true),
                ..Default::default()
            },
            true,
        );
        let registry = Arc::new(Registry::new(
            "Bridge".to_owned(),
            vec![AccessoryEntry {
                aid: 2,
                id: DeviceId::from("d1"),
                name: "Lampe".to_owned(),
                kind: Kind::Lamp,
                shared,
                commands: entry_commands,
            }],
        ));

        let controller_key = SigningKey::generate(&mut OsRng);
        let controller_username = b"controller-1".to_vec();
        let mut store = InMemoryPairingStore::default();
        store.add_pairing(
            controller_username.clone(),
            Pairing {
                public_key: controller_key.verifying_key().to_bytes(),
                admin: true,
            },
        );
        let store: Arc<Mutex<dyn PairingStore>> = Arc::new(Mutex::new(store));
        let identity = Arc::new(identity());
        tokio::spawn(serve_connection(server, identity, store, registry));

        // Unauthenticated: refused.
        client
            .write_all(b"GET /accessories HTTP/1.1\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        assert!(
            read_http_response(&mut client)
                .await
                .0
                .starts_with("HTTP/1.1 470")
        );

        // Pair-Verify M1/M2.
        use x25519_dalek::{EphemeralSecret, PublicKey as X25519PublicKey};
        let controller_secret = EphemeralSecret::random_from_rng(OsRng);
        let controller_public = X25519PublicKey::from(&controller_secret);
        let m1 = tlv::encode(&[
            (0x06, 1u8.into()),
            (0x03, controller_public.as_bytes().to_vec().into()),
        ]);
        send_request(&mut client, "POST", "/pair-verify", &m1).await;
        let (head, m2_body) = read_http_response(&mut client).await;
        assert!(head.starts_with("HTTP/1.1 200"));
        let m2_fields = tlv::decode(&m2_body).unwrap();
        let mut accessory_public = [0u8; 32];
        accessory_public.copy_from_slice(&m2_fields[&0x03]);
        let shared_secret =
            controller_secret.diffie_hellman(&X25519PublicKey::from(accessory_public));

        // Pair-Verify M3/M4: the controller signs (its own public key, its own username, the
        // accessory's public key) - see `PairVerify::handle_m3`'s matching verification.
        let mut material = controller_public.as_bytes().to_vec();
        material.extend_from_slice(&controller_username);
        material.extend_from_slice(&accessory_public);
        let mut signing = controller_key;
        let proof = signing.sign(&material);
        let enc_key = hkdf(
            shared_secret.as_bytes(),
            b"Pair-Verify-Encrypt-Salt",
            b"Pair-Verify-Encrypt-Info",
        );
        let inner = tlv::encode(&[
            (0x01, controller_username.clone().into()),
            (0x0A, proof.to_bytes().to_vec().into()),
        ]);
        let sealed = seal(&enc_key, b"PV-Msg03", &inner);
        let m3 = tlv::encode(&[(0x06, 3u8.into()), (0x05, sealed.into())]);
        send_request(&mut client, "POST", "/pair-verify", &m3).await;
        let (head, m4_body) = read_http_response(&mut client).await;
        assert!(
            head.starts_with("HTTP/1.1 200"),
            "the M4 response must still be sent in plaintext: {head}"
        );
        let m4_fields = tlv::decode(&m4_body).unwrap();
        assert!(
            !m4_fields.contains_key(&0x07),
            "Pair-Verify must have completed, not failed"
        );

        let controller_reads = hkdf(
            shared_secret.as_bytes(),
            b"Control-Salt",
            b"Control-Read-Encryption-Key",
        );
        let controller_writes = hkdf(
            shared_secret.as_bytes(),
            b"Control-Salt",
            b"Control-Write-Encryption-Key",
        );

        // Now send an *encrypted* GET /accessories: this is the controller's first encrypted
        // byte, so the response (unlike M4) must come back encrypted too.
        let request = b"GET /accessories HTTP/1.1\r\nContent-Length: 0\r\n\r\n";
        let framed_request = frame(&controller_writes, 0, request);
        client.write_all(&framed_request).await.unwrap();

        let mut raw = Vec::new();
        let mut scratch = [0u8; 4096];
        let plaintext = loop {
            if let Some(plaintext) = unframe(&controller_reads, 0, &raw) {
                break plaintext;
            }
            let n = client.read(&mut scratch).await.unwrap();
            assert!(
                n > 0,
                "connection closed before a full encrypted frame arrived"
            );
            raw.extend_from_slice(&scratch[..n]);
        };
        let text = String::from_utf8(plaintext).unwrap();
        assert!(text.starts_with("HTTP/1.1 200"), "{text}");
        assert!(text.contains("\"aid\":2"), "{text}");
    }

    fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8]) -> [u8; 32] {
        use hkdf::Hkdf;
        use sha2::Sha512;
        let hk = Hkdf::<Sha512>::new(Some(salt), ikm);
        let mut okm = [0u8; 32];
        hk.expand(info, &mut okm).unwrap();
        okm
    }

    fn seal(key: &[u8; 32], nonce_literal: &[u8; 8], plaintext: &[u8]) -> Vec<u8> {
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(nonce_literal);
        let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
        cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &[],
                },
            )
            .unwrap()
    }

    /// Frames a single-chunk plaintext payload the way a real controller would, starting its own
    /// counter at 0 - good enough for a test payload well under 1024 bytes.
    fn frame(key: &[u8; 32], counter: u64, plaintext: &[u8]) -> Vec<u8> {
        let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
        let len_bytes = (plaintext.len() as u16).to_le_bytes();
        let sealed = cipher
            .encrypt(
                &nonce_for(counter),
                Payload {
                    msg: plaintext,
                    aad: &len_bytes,
                },
            )
            .unwrap();
        let mut out = len_bytes.to_vec();
        out.extend_from_slice(&sealed);
        out
    }

    fn unframe(key: &[u8; 32], counter: u64, data: &[u8]) -> Option<Vec<u8>> {
        if data.len() < 2 {
            return None;
        }
        let len_bytes = [data[0], data[1]];
        let frame_len = u16::from_le_bytes(len_bytes) as usize;
        let ciphertext = data.get(2..2 + frame_len + TAG_LEN)?;
        let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
        cipher
            .decrypt(
                &nonce_for(counter),
                Payload {
                    msg: ciphertext,
                    aad: &len_bytes,
                },
            )
            .ok()
    }

    async fn send_request(
        client: &mut (impl AsyncWrite + Unpin),
        method: &str,
        path: &str,
        body: &[u8],
    ) {
        let head = format!(
            "{method} {path} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        let mut out = head.into_bytes();
        out.extend_from_slice(body);
        client.write_all(&out).await.unwrap();
    }

    /// Reads one plaintext HTTP response: head and body, split at the blank line, trusting
    /// `Content-Length` (every response in this crate sends one).
    async fn read_http_response(client: &mut (impl AsyncRead + Unpin)) -> (String, Vec<u8>) {
        let mut buf = Vec::new();
        loop {
            let mut scratch = [0u8; 4096];
            let n = client.read(&mut scratch).await.unwrap();
            buf.extend_from_slice(&scratch[..n]);
            if let Some(pos) = find_double_crlf(&buf) {
                let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                let content_length = head
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().to_owned())
                    })
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0);
                let body_start = pos + 4;
                while buf.len() < body_start + content_length {
                    let n = client.read(&mut scratch).await.unwrap();
                    buf.extend_from_slice(&scratch[..n]);
                }
                return (head, buf[body_start..body_start + content_length].to_vec());
            }
        }
    }

    fn find_double_crlf(buf: &[u8]) -> Option<usize> {
        buf.windows(4).position(|window| window == b"\r\n\r\n")
    }
}
