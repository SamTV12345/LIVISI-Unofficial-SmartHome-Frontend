//! A packet as the CC1101 radio chip of the devices builds it: a length, that many bytes and a
//! checksum, all of it whitened. What the devices say in it is encrypted and not read here.

use alloc::vec::Vec;

/// What every packet starts with. After it comes a word of 16 bits, twice. The word is not the same
/// for all devices, so it is not looked for by its value.
pub const PREAMBLE: [u8; 2] = [0xAA, 0xAA];
pub const FREQUENCY_HZ: u32 = 868_300_000;
pub const BITS_PER_SECOND: u32 = 9_993;
pub const DEVIATION_HZ: u32 = 19_043;

/// So many bytes after the preamble are recorded, whatever they are. The answer to a packet comes
/// some 15 ms after it, and a whole exchange is kept in one recording so `packets` can pull the
/// pieces out of it.
///
/// It has to be long enough for the longest exchange, not just a short one. The device inclusion is
/// the long case: the request (~55 bytes) is followed by the accept, which carries the encrypted
/// network key and is itself ~58 bytes. Request, gap and accept together are about 130 bytes, right
/// at the old window of 128, so the accept lost its last bytes and its checksum, and `packets`
/// dropped it. The chip records at most 255 bytes (a byte of length), so the window is opened all
/// the way to be sure the accept and the confirmation after it fit, with room to spare (~200 ms at
/// this bit rate).
pub const RAW_LEN: usize = 255;

const CHECKSUM_LEN: usize = 2;
/// The word that starts a packet, twice.
const START_BITS: usize = 32;

/// The packets of a recording whose checksum is right, and at which bit they start.
pub fn packets(raw: &[u8]) -> Vec<(usize, Vec<u8>)> {
    packets_with_sync(raw)
        .into_iter()
        .map(|(at, _sync, content)| (at, content))
        .collect()
}

/// Like [`packets`], but also reports the 16-bit sync word each packet was heard on.
pub fn packets_with_sync(raw: &[u8]) -> Vec<(usize, [u8; 2], Vec<u8>)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at + START_BITS < raw.len() * 8 {
        let packet = starts_at(raw, at)
            .and_then(|sync| decode(raw, at + START_BITS).map(|content| (sync, content)));
        if let Some((sync, content)) = packet {
            let length = START_BITS + (1 + content.len() + CHECKSUM_LEN) * 8;
            found.push((at, sync, content));
            at += length;
        } else {
            at += 1;
        }
    }
    found
}

/// Whether something in a recording starts like a packet, readable or not. Noise can look like a
/// preamble.
pub fn is_packet(raw: &[u8]) -> bool {
    (0..raw.len() * 8).any(|at| starts_at(raw, at).is_some())
}

/// The sync word a packet starts with, if one is there: a 16-bit word whose two bytes differ,
/// repeated once (the preamble repeats itself too).
fn starts_at(raw: &[u8], at: usize) -> Option<[u8; 2]> {
    let word = |at| Some([byte_at(raw, at)?, byte_at(raw, at + 8)?]);
    let start = word(at)?;
    (start[0] != start[1] && word(at + 16) == Some(start)).then_some(start)
}

fn byte_at(raw: &[u8], bit: usize) -> Option<u8> {
    let two = [
        *raw.get(bit / 8)?,
        raw.get(bit / 8 + 1).copied().unwrap_or(0),
    ];
    (bit + 8 <= raw.len() * 8).then(|| (u16::from_be_bytes(two) << (bit % 8)).to_be_bytes()[0])
}

fn decode(raw: &[u8], start: usize) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = (start..)
        .step_by(8)
        .map_while(|bit| byte_at(raw, bit))
        .collect();
    whiten(&mut bytes);
    let length = usize::from(*bytes.first()?);
    let end = 1 + length;
    if length == 0 || bytes.len() < end + CHECKSUM_LEN {
        return None;
    }
    let sent = u16::from_be_bytes([bytes[end], bytes[end + 1]]);
    (checksum(&bytes[..end]) == sent).then(|| bytes[1..end].to_vec())
}

/// Puts the PN9 sequence over the bytes, or takes it off again.
pub fn whiten(bytes: &mut [u8]) {
    let mut register: u16 = 0x1FF;
    for byte in bytes {
        *byte ^= register.to_le_bytes()[0];
        for _ in 0..8 {
            let bit = (register ^ (register >> 5)) & 1;
            register = (register >> 1) | (bit << 8);
        }
    }
}

/// CRC-16 with the polynomial 0x8005 and all ones at the start.
fn checksum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF, |mut crc, byte| {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x8005
            };
        }
        crc
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is on air for `content`, without the preamble.
    fn on_air(start: [u8; 2], content: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::from([content.len() as u8]);
        bytes.extend(content);
        bytes.extend(checksum(&bytes).to_be_bytes());
        whiten(&mut bytes);
        [&start[..], &start, &bytes].concat()
    }

    /// The recording starts `late` bits later than the bytes.
    fn shifted(bytes: &[u8], late: usize) -> Vec<u8> {
        (late..)
            .step_by(8)
            .map_while(|bit| byte_at(bytes, bit))
            .collect()
    }

    fn contents(raw: &[u8]) -> Vec<Vec<u8>> {
        packets(raw)
            .into_iter()
            .map(|(_, content)| content)
            .collect()
    }

    #[test]
    fn the_whitening_is_the_one_of_the_chip() {
        // The start of the sequence as Texas Instruments prints it in design note DN509.
        let mut zeros = [0; 16];
        whiten(&mut zeros);
        assert_eq!(
            zeros,
            [
                0xFF, 0xE1, 0x1D, 0x9A, 0xED, 0x85, 0x33, 0x24, 0xEA, 0x7A, 0xD2, 0x39, 0x70, 0x97,
                0x57, 0x0A
            ]
        );
    }

    #[test]
    fn the_checksum_is_the_one_of_the_chip() {
        // The check value of CRC-16/CMS.
        assert_eq!(checksum(b"123456789"), 0xAEE7);
    }

    #[test]
    fn a_packet_is_read_whatever_word_it_starts_with() {
        for start in [[0x51, 0x6E], [0x31, 0xB5], [0x9A, 0x7D]] {
            let raw = [&PREAMBLE[..], &on_air(start, b"hello"), &[0xA5; 40]].concat();
            assert_eq!(packets(&raw), [(16, b"hello".to_vec())]);
            assert!(is_packet(&raw));
        }
    }

    #[test]
    fn a_packet_is_found_at_every_bit() {
        let raw = [&PREAMBLE[..], &on_air([0x51, 0x6E], b"hello"), &[0xA5; 9]].concat();
        for late in 0..16 {
            assert_eq!(contents(&shifted(&raw, late)), [b"hello"], "{late} bits");
        }
    }

    #[test]
    fn the_answer_in_the_same_recording_is_read_too() {
        let asked = on_air([0x51, 0x6E], b"on!");
        let answered = on_air([0x51, 0x6E], b"done");
        let later = [&PREAMBLE[..], &answered, &[0xA5; 9]].concat();
        let raw = [&asked[..], &[0xF7; 11], &shifted(&later, 3)].concat();
        assert_eq!(contents(&raw), [b"on!".to_vec(), b"done".to_vec()]);
    }

    #[test]
    fn a_single_wrong_bit_is_noticed() {
        let mut raw = on_air([0x51, 0x6E], b"hello");
        raw[7] ^= 1;
        assert!(packets(&raw).is_empty());
        // It still was one, and that is worth knowing.
        assert!(is_packet(&raw));
    }

    #[test]
    fn a_packet_that_is_cut_off_is_not_read() {
        let raw = on_air([0x51, 0x6E], b"hello");
        for length in 0..raw.len() {
            assert!(packets(&raw[..length]).is_empty());
        }
    }

    #[test]
    fn a_packet_after_a_long_preamble_is_one() {
        let raw = [&[0xAA; 60][..], &on_air([0x51, 0x6E], b"hello")].concat();
        assert!(is_packet(&raw));
        assert_eq!(contents(&raw), [b"hello"]);
    }

    #[test]
    fn a_preamble_alone_is_no_packet() {
        assert!(!is_packet(&[0xAA; RAW_LEN]));
        assert!(!is_packet(&[0; RAW_LEN]));
        assert!(!is_packet(&[]));
    }
}
