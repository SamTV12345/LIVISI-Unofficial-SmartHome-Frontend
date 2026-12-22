//! A packet as the CC1101 radio chip of the devices builds it: a length, that many bytes and a
//! checksum, all of it whitened. What the devices say in it is encrypted and not read here.

use alloc::vec::Vec;

/// How a packet starts in daily use.
pub const SYNC: [u8; 2] = [0x9A, 0x7D];
pub const FREQUENCY_HZ: u32 = 868_300_000;
pub const BITS_PER_SECOND: u32 = 9_993;
pub const DEVIATION_HZ: u32 = 19_043;

/// So many bytes after the sync word are recorded, whatever the packet says: the receive buffer of
/// the devices' chip has as many, and the checksum is only looked at afterwards.
pub const RAW_LEN: usize = 64;

const CHECKSUM_LEN: usize = 2;

/// The content of a packet whose checksum is right.
pub fn decode(raw: &[u8]) -> Option<Vec<u8>> {
    // The chip can send the sync word twice; then the second one is still in front.
    let repeated = raw.strip_prefix(&SYNC);
    decode_at_start(raw).or_else(|| repeated.and_then(decode_at_start))
}

fn decode_at_start(raw: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = raw.to_vec();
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

    /// What is on air for `content`, followed by noise.
    fn on_air(content: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::from([content.len() as u8]);
        bytes.extend(content);
        bytes.extend(checksum(&bytes).to_be_bytes());
        whiten(&mut bytes);
        bytes.resize(RAW_LEN, 0xA5);
        bytes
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
    fn a_packet_is_read_and_the_noise_after_it_is_not() {
        assert_eq!(decode(&on_air(b"hello")).as_deref(), Some(&b"hello"[..]));
    }

    #[test]
    fn a_repeated_sync_word_is_skipped() {
        let mut raw = SYNC.to_vec();
        raw.extend(on_air(b"hello"));
        assert_eq!(decode(&raw).as_deref(), Some(&b"hello"[..]));
    }

    #[test]
    fn a_single_wrong_bit_is_noticed() {
        let mut raw = on_air(b"hello");
        raw[3] ^= 1;
        assert_eq!(decode(&raw), None);
    }

    #[test]
    fn a_length_beyond_the_recording_is_no_packet() {
        let mut raw = [200, 1, 2, 3];
        whiten(&mut raw);
        assert_eq!(decode(&raw), None);
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[0xFF]), None);
    }
}
