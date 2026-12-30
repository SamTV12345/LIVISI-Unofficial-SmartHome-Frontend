//! The door for a radio receiver: a small board that listens to what the devices send and hands it
//! over (`livisi_radio::link`). It has a port of its own, which is only open when `RADIO_PORT` is
//! set, and lets in nobody who does not have the key.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use livisi_postgres::PostgresReceiverKey;
use livisi_radio::frame;
use livisi_radio::link::{self, Command, Key, Link, Message};

use crate::shc_protocol::{DeviceProtocol, PacketMeta, ProtocolEvent};
use serde::Serialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Semaphore, mpsc};
use tokio::time::timeout;

const KEPT_PACKETS: usize = 500;
/// Whoever does not prove quickly that they have the key is sent away.
const TIME_TO_KNOCK: Duration = Duration::from_secs(10);
/// The board says every ten seconds that it is there.
const LONGEST_SILENCE: Duration = Duration::from_secs(35);
/// More than one board at a time is not expected; the rest is for reconnecting ones.
const CONNECTIONS: usize = 8;

#[derive(Clone)]
pub(crate) struct Receiver(Arc<Shared>);

struct Shared {
    port: u16,
    key: Key,
    heard: Mutex<Heard>,
    /// SHC mode: the controller brain that reads the devices' packets. `None`
    /// means SHC mode is off and packets are only recorded, as before.
    protocol: Option<Arc<dyn DeviceProtocol>>,
    /// Standalone mode: where the engine's events go so they can drive the
    /// home (a device heard marks it reachable, a decoded state updates it).
    /// `None` in proxy mode, whose home is the SHC's; then the events are only
    /// logged, as before.
    events: Option<mpsc::UnboundedSender<ProtocolEvent>>,
}

#[derive(Default)]
struct Heard {
    connections: u64,
    board: Option<Board>,
    packets: VecDeque<Packet>,
    packet_count: u64,
}

struct Board {
    connection: u64,
    view: BoardView,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BoardView {
    pub address: String,
    pub connected_at: DateTime<Utc>,
    /// The strongest signal in the last ten seconds, once the board has reported it.
    pub strongest_dbm: Option<i16>,
    pub lost: u32,
}

/// A packet as it was heard.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Packet {
    pub number: u64,
    pub at: DateTime<Utc>,
    /// Only known for the first packet of a recording.
    pub dbm: Option<i16>,
    /// What the device sent, if the checksum is right. In SHC mode this is the
    /// engine's decoded summary when it could read the packet; otherwise the
    /// still-encrypted bytes as hex.
    pub content: Option<String>,
    /// What was on air, for when it cannot be made sense of.
    pub raw: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReceiverView {
    pub port: u16,
    pub key: String,
    pub board: Option<BoardView>,
    /// The newest first.
    pub packets: Vec<Packet>,
}

fn entropy(bytes: &mut [u8]) {
    getrandom::fill(bytes).expect("the system has randomness");
}

impl Receiver {
    /// Opens the port and lets boards in from then on. `protocol` turns on SHC
    /// mode: when present, each packet heard is handed to it; `None` keeps the
    /// gateway a passive listener.
    pub async fn open(
        port: u16,
        store: &PostgresReceiverKey,
        protocol: Option<Arc<dyn DeviceProtocol>>,
        events: Option<mpsc::UnboundedSender<ProtocolEvent>>,
    ) -> Result<Self, String> {
        let fresh = Key::generate(entropy).to_text();
        let key = Key::from_text(&store.get_or_store(&fresh).await?)
            .ok_or("The stored key of the radio receiver cannot be read")?;
        let listener = TcpListener::bind(("0.0.0.0", port))
            .await
            .map_err(|err| format!("Could not open port {port} for the radio receiver: {err}"))?;
        let port = listener.local_addr().map_err(|err| err.to_string())?.port();
        let receiver = Self(Arc::new(Shared {
            port,
            key,
            heard: Mutex::default(),
            protocol,
            events,
        }));
        log::info!("Waiting for a radio receiver on port {port}.");
        tokio::spawn(receiver.clone().let_in(listener));
        Ok(receiver)
    }

    pub fn view(&self) -> ReceiverView {
        let heard = self.heard();
        ReceiverView {
            port: self.0.port,
            key: self.0.key.to_text(),
            board: heard.board.as_ref().map(|board| board.view.clone()),
            packets: heard.packets.iter().rev().cloned().collect(),
        }
    }

    /// Turn pairing mode on or off. In pairing mode the engine listens for a device's
    /// inclusion request and pairs it if its key is on file. With no engine (the
    /// open-source build) there is nothing to turn on.
    pub async fn set_pairing(&self, on: bool) -> bool {
        match &self.0.protocol {
            Some(protocol) => protocol.set_pairing(on).await,
            None => false,
        }
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.0.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn let_in(self, listener: TcpListener) {
        let places = Arc::new(Semaphore::new(CONNECTIONS));
        loop {
            let (stream, address) = match listener.accept().await {
                Ok(accepted) => accepted,
                Err(err) => {
                    log::warn!("The radio receiver could not be let in: {err}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            };
            let Ok(place) = places.clone().try_acquire_owned() else {
                continue;
            };
            let receiver = self.clone();
            tokio::spawn(async move {
                let _place = place;
                receiver.serve(stream, address).await;
            });
        }
    }

    async fn serve(&self, mut stream: TcpStream, address: SocketAddr) {
        let link = match timeout(TIME_TO_KNOCK, self.knocked(&mut stream)).await {
            Ok(Ok(link)) => link,
            Ok(Err(reason)) => {
                log::warn!("A radio receiver at {} was refused: {reason}", address.ip());
                return;
            }
            Err(_) => return,
        };
        let connection = self.arrived(address);
        log::info!("The radio receiver at {} is connected.", address.ip());
        let reason = self.listen(&mut stream, link, connection).await;
        self.left(connection);
        log::info!("The radio receiver at {} is gone: {reason}", address.ip());
    }

    async fn knocked(&self, stream: &mut TcpStream) -> Result<Link, String> {
        let first = read_part(stream).await?;
        let (link, answer) =
            link::answer(&self.0.key, entropy, &first).map_err(|err| err.to_string())?;
        stream
            .write_all(&link::framed(&answer))
            .await
            .map_err(|err| err.to_string())?;
        Ok(link)
    }

    /// Takes what the board says until it stops; returns why.
    async fn listen(&self, stream: &mut TcpStream, mut link: Link, connection: u64) -> String {
        loop {
            let part = match timeout(LONGEST_SILENCE, read_part(stream)).await {
                Ok(Ok(part)) => part,
                Ok(Err(reason)) => return reason,
                Err(_) => return "it has not said anything for too long".to_string(),
            };
            let outbound = match link.open(&part) {
                Ok(message) => self.take(message, connection),
                Err(reason) => return reason.to_string(),
            };
            // Anything the engine wants on air (e.g. a NetworkAccept) goes back to
            // the board as a Transmit command, which it sends unchanged.
            for raw in outbound {
                let sealed = match link.seal_command(&Command::Transmit { raw }) {
                    Ok(sealed) => sealed,
                    Err(_) => {
                        log::warn!("The radio receiver's transmit command could not be sealed.");
                        continue;
                    }
                };
                if let Err(err) = stream.write_all(&link::framed(&sealed)).await {
                    return err.to_string();
                }
            }
        }
    }

    fn arrived(&self, address: SocketAddr) -> u64 {
        let mut heard = self.heard();
        heard.connections += 1;
        let connection = heard.connections;
        heard.board = Some(Board {
            connection,
            view: BoardView {
                address: address.ip().to_string(),
                connected_at: Utc::now(),
                strongest_dbm: None,
                lost: 0,
            },
        });
        connection
    }

    /// A board that lost its connection can be back before the old one is noticed to be dead.
    fn left(&self, connection: u64) {
        let mut heard = self.heard();
        heard.board.take_if(|board| board.connection == connection);
    }

    /// Hands a packet to the engine. Returns what the view shows for its bytes (in
    /// SHC mode the engine's decoded summary when it could read the packet,
    /// otherwise the still-encrypted bytes as hex) and any frames the engine wants
    /// sent back on air. Events the engine raises are logged for now.
    fn read_packet(
        &self,
        bytes: &[u8],
        dbm: Option<i16>,
        at: DateTime<Utc>,
        number: u64,
        sync: Option<[u8; 2]>,
    ) -> (String, Vec<Vec<u8>>) {
        let Some(protocol) = &self.0.protocol else {
            return (link::to_hex(bytes), Vec::new());
        };
        let outcome = protocol.on_packet(bytes, &PacketMeta { dbm, at, sync });
        for event in &outcome.events {
            log::debug!("Radio packet {number}: {event:?}");
            // Hand the event to the home (standalone). Unbounded and
            // non-blocking so the packet path never waits; the only error is a
            // consumer that is gone, which we cannot help.
            if let Some(events) = &self.0.events {
                let _ = events.send(event.clone());
            }
        }
        let content = outcome.decoded.unwrap_or_else(|| link::to_hex(bytes));
        (content, outcome.outbound)
    }

    fn take(&self, message: Message, connection: u64) -> Vec<Vec<u8>> {
        let mut heard = self.heard();
        let mut outbound = Vec::new();
        match message {
            Message::Heard { age_ms, dbm, raw } => {
                let at = Utc::now() - TimeDelta::milliseconds(age_ms.into());
                let raw_text = link::to_hex(&raw);
                let mut packets: Vec<(usize, Option<[u8; 2]>, Option<Vec<u8>>)> =
                    frame::packets_with_sync(&raw)
                        .into_iter()
                        .map(|(bit, sync, content)| (bit, Some(sync), Some(content)))
                        .collect();
                if packets.is_empty() {
                    packets.push((0, None, None));
                }
                for (nth, (bit, sync, bytes)) in packets.into_iter().enumerate() {
                    heard.packet_count += 1;
                    let number = heard.packet_count;
                    let at = at + time_on_air(bit);
                    let dbm = (nth == 0).then_some(dbm);
                    let content = bytes.map(|bytes| {
                        let (content, mut frames) = self.read_packet(&bytes, dbm, at, number, sync);
                        outbound.append(&mut frames);
                        content
                    });
                    let packet = Packet {
                        number,
                        at,
                        dbm,
                        content,
                        raw: raw_text.clone(),
                    };
                    if heard.packets.len() == KEPT_PACKETS {
                        heard.packets.pop_front();
                    }
                    heard.packets.push_back(packet);
                }
            }
            Message::Alive {
                strongest_dbm,
                lost,
                ..
            } => {
                if let Some(board) = &mut heard.board
                    && board.connection == connection
                {
                    board.view.strongest_dbm = Some(strongest_dbm);
                    board.view.lost = lost;
                }
            }
        }
        outbound
    }
}

fn time_on_air(bits: usize) -> TimeDelta {
    TimeDelta::milliseconds(bits as i64 * 1000 / i64::from(frame::BITS_PER_SECOND))
}

async fn read_part(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut length = [0; 2];
    stream
        .read_exact(&mut length)
        .await
        .map_err(|err| err.to_string())?;
    let mut part = vec![0; link::announced(length).map_err(|err| err.to_string())?];
    stream
        .read_exact(&mut part)
        .await
        .map_err(|err| err.to_string())?;
    Ok(part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shc_protocol::PacketOutcome;

    /// A protocol that reports one device-seen for every packet.
    struct Seen;

    #[async_trait::async_trait]
    impl DeviceProtocol for Seen {
        fn on_packet(&self, _packet: &[u8], _meta: &PacketMeta) -> PacketOutcome {
            PacketOutcome {
                decoded: Some("seen".to_string()),
                events: vec![ProtocolEvent::DeviceSeen {
                    address: "ab12cd".to_string(),
                }],
                ..Default::default()
            }
        }
    }

    fn receiver_with(
        protocol: Option<Arc<dyn DeviceProtocol>>,
        events: Option<mpsc::UnboundedSender<ProtocolEvent>>,
    ) -> Receiver {
        Receiver(Arc::new(Shared {
            port: 0,
            key: Key::generate(entropy),
            heard: Mutex::default(),
            protocol,
            events,
        }))
    }

    #[test]
    fn a_decoded_packets_events_reach_the_sink() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let receiver = receiver_with(Some(Arc::new(Seen)), Some(tx));

        let (content, _frames) = receiver.read_packet(&[0x01], Some(-50), Utc::now(), 1, None);

        assert_eq!(content, "seen");
        match rx.try_recv() {
            Ok(ProtocolEvent::DeviceSeen { address }) => assert_eq!(address, "ab12cd"),
            other => panic!("expected a forwarded DeviceSeen, got {other:?}"),
        }
    }

    #[test]
    fn without_a_sink_the_packet_still_reads_and_nothing_is_forwarded() {
        // Proxy mode has no sink; the engine's events are only logged, and the
        // packet is still decoded for the receiver view.
        let receiver = receiver_with(Some(Arc::new(Seen)), None);

        let (content, _frames) = receiver.read_packet(&[0x01], None, Utc::now(), 1, None);

        assert_eq!(content, "seen");
    }
}
