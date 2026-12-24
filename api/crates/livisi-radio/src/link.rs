//! The connection from a receiver board to the gateway. Both know the same key; nobody without it
//! can connect, listen in or say something in the name of the other (Noise, `NNpsk0`).
//!
//! On the wire every part is preceded by its length in two bytes. The board begins with
//! [`Knock`], the gateway answers, and from then on the board sends [`Message`]s.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::{self, Write};

use serde::{Deserialize, Serialize};
use snow::params::{CipherChoice, DHChoice, HashChoice, NoiseParams};
use snow::resolvers::{CryptoResolver, DefaultResolver};
use snow::types::{Cipher, Dh, Hash, Random};
use snow::{Builder, HandshakeState, TransportState};

const PATTERN: &str = "Noise_NNpsk0_25519_ChaChaPoly_SHA256";
/// Changes when board and gateway would no longer understand each other.
const VERSION: &[u8] = b"livisi-radio 1";
/// No part is longer; whoever announces more is not one of us.
pub const LONGEST_PART: usize = 1024;
const TAG_LEN: usize = 16;

/// Fills the bytes with randomness fit for keys.
pub type Entropy = fn(&mut [u8]);

/// Whatever went wrong: a wrong key, a changed byte, another version. It is not told apart, because
/// the other side could be anybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the other side does not have the same key or version")
    }
}

impl From<snow::Error> for Refused {
    fn from(_: snow::Error) -> Self {
        Self
    }
}

/// The secret that board and gateway share.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key([u8; 32]);

impl Key {
    pub fn generate(entropy: Entropy) -> Self {
        let mut bytes = [0; 32];
        entropy(&mut bytes);
        Self(bytes)
    }

    /// Reads what [`Key::to_text`] wrote; spaces and capitals do not matter.
    pub fn from_text(text: &str) -> Option<Self> {
        let digits: Vec<u8> = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| c.to_digit(16).map(|digit| digit as u8))
            .collect::<Option<_>>()?;
        let bytes: Vec<u8> = digits
            .chunks(2)
            .map(|d| d.iter().fold(0, |b, d| b << 4 | d))
            .collect();
        (digits.len() == 64).then_some(())?;
        Some(Self(bytes.try_into().ok()?))
    }

    pub fn to_text(&self) -> String {
        to_hex(&self.0)
    }
}

/// The key must not end up in a log.
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(…)")
    }
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// What a board has to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Message {
    /// Something came in on the radio. It is handed over as it is on air.
    Heard {
        /// How long ago, because a packet can have waited for the connection.
        age_ms: u32,
        dbm: i16,
        raw: Vec<u8>,
    },
    /// Sent regularly, so that silence means that the board is gone.
    Alive {
        uptime_s: u32,
        /// The strongest signal since the last time, whether it was a packet or not.
        strongest_dbm: i16,
        /// Packets that were thrown away because the connection was down for too long.
        lost: u32,
    },
}

/// What the gateway tells the board to do. The board is a dumb bridge, so the only
/// command is to put bytes on air exactly as given (e.g. a NetworkAccept the gateway
/// built during inclusion). It travels on the gateway→board direction of the same
/// connection; the board answers with [`Message`]s as before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Transmit these bytes on air, unchanged.
    Transmit { raw: Vec<u8> },
}

/// The board's side of getting to know each other.
pub struct Knock(HandshakeState);

impl Knock {
    pub fn new(key: &Key, entropy: Entropy) -> Result<(Self, Vec<u8>), Refused> {
        let mut state = builder(key, entropy)?.build_initiator()?;
        let first = write(&mut state)?;
        Ok((Self(state), first))
    }

    pub fn answered(mut self, answer: &[u8]) -> Result<Link, Refused> {
        self.0.read_message(answer, &mut [0; LONGEST_PART])?;
        Ok(Link(self.0.into_transport_mode()?))
    }
}

/// The gateway's side: what to answer to the first part, and the connection.
pub fn answer(key: &Key, entropy: Entropy, first: &[u8]) -> Result<(Link, Vec<u8>), Refused> {
    let mut state = builder(key, entropy)?.build_responder()?;
    state.read_message(first, &mut [0; LONGEST_PART])?;
    let answer = write(&mut state)?;
    Ok((Link(state.into_transport_mode()?), answer))
}

/// A connection on which both sides have proven that they have the key.
pub struct Link(TransportState);

impl Link {
    /// Seal a board→gateway [`Message`].
    pub fn seal(&mut self, message: &Message) -> Result<Vec<u8>, Refused> {
        self.seal_any(message)
    }

    /// Open a board→gateway [`Message`].
    pub fn open(&mut self, sealed: &[u8]) -> Result<Message, Refused> {
        self.open_any(sealed)
    }

    /// Seal a gateway→board [`Command`].
    pub fn seal_command(&mut self, command: &Command) -> Result<Vec<u8>, Refused> {
        self.seal_any(command)
    }

    /// Open a gateway→board [`Command`].
    pub fn open_command(&mut self, sealed: &[u8]) -> Result<Command, Refused> {
        self.open_any(sealed)
    }

    fn seal_any<T: Serialize>(&mut self, value: &T) -> Result<Vec<u8>, Refused> {
        let plain = postcard::to_allocvec(value).map_err(|_| Refused)?;
        let mut sealed = vec![0; plain.len() + TAG_LEN];
        self.0.write_message(&plain, &mut sealed)?;
        Ok(sealed)
    }

    fn open_any<T: for<'de> Deserialize<'de>>(&mut self, sealed: &[u8]) -> Result<T, Refused> {
        let mut plain = vec![0; sealed.len()];
        let length = self.0.read_message(sealed, &mut plain)?;
        postcard::from_bytes(&plain[..length]).map_err(|_| Refused)
    }
}

/// A part with its length in front, ready for the wire.
pub fn framed(part: &[u8]) -> Vec<u8> {
    let length = u16::try_from(part.len()).expect("no part is longer than LONGEST_PART");
    let mut framed = length.to_be_bytes().to_vec();
    framed.extend(part);
    framed
}

/// The length a part announces, unless it is absurd.
pub fn announced(length: [u8; 2]) -> Result<usize, Refused> {
    let length = usize::from(u16::from_be_bytes(length));
    (length <= LONGEST_PART).then_some(length).ok_or(Refused)
}

fn builder(key: &Key, entropy: Entropy) -> Result<Builder<'_>, Refused> {
    let params: NoiseParams = PATTERN.parse()?;
    Ok(Builder::with_resolver(params, Box::new(Resolver(entropy)))
        .prologue(VERSION)?
        .psk(0, &key.0)?)
}

fn write(state: &mut HandshakeState) -> Result<Vec<u8>, Refused> {
    let mut part = vec![0; LONGEST_PART];
    let length = state.write_message(&[], &mut part)?;
    part.truncate(length);
    Ok(part)
}

/// The usual cryptography, with the randomness of whoever uses it: the board has no system to ask.
struct Resolver(Entropy);

impl CryptoResolver for Resolver {
    fn resolve_rng(&self) -> Option<Box<dyn Random>> {
        Some(Box::new(Source(self.0)))
    }

    fn resolve_dh(&self, choice: &DHChoice) -> Option<Box<dyn Dh>> {
        DefaultResolver.resolve_dh(choice)
    }

    fn resolve_hash(&self, choice: &HashChoice) -> Option<Box<dyn Hash>> {
        DefaultResolver.resolve_hash(choice)
    }

    fn resolve_cipher(&self, choice: &CipherChoice) -> Option<Box<dyn Cipher>> {
        DefaultResolver.resolve_cipher(choice)
    }
}

struct Source(Entropy);

impl Random for Source {
    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), snow::Error> {
        (self.0)(bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entropy(bytes: &mut [u8]) {
        getrandom::fill(bytes).unwrap();
    }

    fn heard() -> Message {
        Message::Heard {
            age_ms: 7,
            dbm: -71,
            raw: vec![1, 2, 3],
        }
    }

    fn connected() -> (Link, Link) {
        let key = Key::generate(entropy);
        let (knock, first) = Knock::new(&key, entropy).unwrap();
        let (gateway, reply) = answer(&key, entropy, &first).unwrap();
        (knock.answered(&reply).unwrap(), gateway)
    }

    #[test]
    fn what_the_board_says_arrives() {
        let (mut board, mut gateway) = connected();
        let sealed = board.seal(&heard()).unwrap();
        assert_eq!(gateway.open(&sealed), Ok(heard()));
    }

    #[test]
    fn a_command_reaches_the_board() {
        let (mut board, mut gateway) = connected();
        let command = Command::Transmit {
            raw: vec![0x11, 0x69, 0xe5, 0x94],
        };
        let sealed = gateway.seal_command(&command).unwrap();
        assert_eq!(board.open_command(&sealed), Ok(command));
    }

    #[test]
    fn both_directions_run_at_once() {
        // The board keeps reporting while the gateway sends a command; the two
        // directions have their own keys, so neither disturbs the other.
        let (mut board, mut gateway) = connected();
        let up = board.seal(&heard()).unwrap();
        let down = gateway
            .seal_command(&Command::Transmit { raw: vec![0xab] })
            .unwrap();
        assert_eq!(gateway.open(&up), Ok(heard()));
        assert_eq!(
            board.open_command(&down),
            Ok(Command::Transmit { raw: vec![0xab] })
        );
    }

    #[test]
    fn nobody_gets_in_with_another_key() {
        let (_, first) = Knock::new(&Key::generate(entropy), entropy).unwrap();
        assert!(answer(&Key::generate(entropy), entropy, &first).is_err());
    }

    #[test]
    fn a_changed_or_repeated_part_is_refused() {
        let (mut board, mut gateway) = connected();
        let mut changed = board.seal(&heard()).unwrap();
        changed[2] ^= 1;
        assert_eq!(gateway.open(&changed), Err(Refused));

        let (mut board, mut gateway) = connected();
        let sealed = board.seal(&heard()).unwrap();
        gateway.open(&sealed).unwrap();
        assert_eq!(gateway.open(&sealed), Err(Refused));
    }

    #[test]
    fn a_recorded_beginning_does_not_open_a_connection() {
        let key = Key::generate(entropy);
        let (knock, first) = Knock::new(&key, entropy).unwrap();
        let (mut gateway, reply) = answer(&key, entropy, &first).unwrap();
        let sealed = knock.answered(&reply).unwrap().seal(&heard()).unwrap();
        gateway.open(&sealed).unwrap();

        // Somebody who only recorded all of that plays it again.
        let (mut again, _) = answer(&key, entropy, &first).unwrap();
        assert_eq!(again.open(&sealed), Err(Refused));
    }

    #[test]
    fn a_key_can_be_written_down_and_typed_in() {
        let key = Key::generate(entropy);
        let typed = alloc::format!(" {}\n", key.to_text().to_uppercase());
        assert_eq!(Key::from_text(&typed), Some(key.clone()));
        assert_eq!(Key::from_text(&key.to_text()[1..]), None);
        assert_eq!(Key::from_text("not a key"), None);
        assert_eq!(alloc::format!("{key:?}"), "Key(…)");
    }

    #[test]
    fn an_absurd_length_is_refused() {
        assert_eq!(announced([0, 9]), Ok(9));
        assert_eq!(announced([0xFF, 0xFF]), Err(Refused));
        assert_eq!(framed(&[5, 6]), [0, 2, 5, 6]);
    }
}
