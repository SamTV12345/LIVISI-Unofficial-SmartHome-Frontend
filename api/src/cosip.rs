//! How the hub wraps the network key for a CoSip/BidCos device when it is taken into the network,
//! and how a recording of that exchange can be read again.
//!
//! The original hub does this in `RWE.SmartHome.SHC.DeviceManager` and `SipcosCommandHandler`. It
//! is plain AES-128 used as a stream: a sixteen-byte block is built from the device's SGTIN and a
//! counter, that block is encrypted, and the result is the key stream that is XOR-ed onto the data.
//! Nothing here talks to a server and nothing uses the hub's TPM key; the TPM key was only the
//! client certificate for the (now dead) cloud. The network key itself is random — the hub draws it
//! once and only ever hands it over wrapped, so it is never derived from anything.
//!
//! The wrapping has two layers and a short tag, each its own counter:
//!
//! ```text
//! block(off)   = sgtin[0..12] ++ be32(security_sequence + off)
//! stream(k,off) = aes128(k, block(off))                       // sixteen bytes
//!
//! once   = network_key XOR stream(one_time_key, 3)            // inner layer, the hub's one-time key
//! twice  = once        XOR stream(device_key,   2)            // outer layer, the device's own key
//! tag    = (twice      XOR stream(device_key,   1))[0..4]     // four-byte authentication
//! ```
//!
//! `twice` and `tag` are what goes on air; `once` never leaves the hub. Reading a recording is the
//! same steps backwards: peel the device-key layer, then the one-time-key layer. The device key
//! comes from the hub's key store, everything else from the recording.
//!
//! This is the hub's work, not the receiver board's: the board only puts bytes on air. So this lives
//! in the gateway, not in `livisi-radio`.

use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::Aes128;

/// The counter added to the sequence number for the inner (one-time-key) layer.
const INNER: u32 = 3;
/// For the outer (device-key) layer.
const OUTER: u32 = 2;
/// For the four-byte authentication tag.
const TAG: u32 = 1;

/// The sixteen-byte block that is encrypted to make a key stream: the SGTIN, then the sequence
/// number raised by `offset`, big-endian, in the last four bytes.
fn block(sgtin: &[u8; 12], security_sequence: &[u8; 4], offset: u32) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[..12].copy_from_slice(sgtin);
    let counter = u32::from_be_bytes(*security_sequence).wrapping_add(offset);
    out[12..].copy_from_slice(&counter.to_be_bytes());
    out
}

/// One AES-128 block, which is the whole key stream here: the data is never longer than a block.
fn stream(key: &[u8; 16], sgtin: &[u8; 12], security_sequence: &[u8; 4], offset: u32) -> [u8; 16] {
    let cipher = Aes128::new(&Array::from(*key));
    let mut block = Array::from(block(sgtin, security_sequence, offset));
    cipher.encrypt_block(&mut block);
    let mut out = [0u8; 16];
    out.copy_from_slice(&block[..]);
    out
}

fn xor(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
    let mut out = [0u8; 16];
    for i in 0..16 {
        out[i] = a[i] ^ b[i];
    }
    out
}

/// What the device sends on air: the two sixteen-byte values are `twice` (the wrapped key) and the
/// one-time key; `tag` are the four authentication bytes.
pub struct Wrapped {
    pub twice: [u8; 16],
    pub tag: [u8; 4],
}

/// Wraps `network_key` the way the hub would, for a device whose own key is `device_key`, using the
/// hub's `one_time_key`. Returns what would go on air.
pub fn wrap(
    network_key: &[u8; 16],
    one_time_key: &[u8; 16],
    device_key: &[u8; 16],
    sgtin: &[u8; 12],
    security_sequence: &[u8; 4],
) -> Wrapped {
    let once = xor(network_key, &stream(one_time_key, sgtin, security_sequence, INNER));
    let twice = xor(&once, &stream(device_key, sgtin, security_sequence, OUTER));
    let tag_stream = stream(device_key, sgtin, security_sequence, TAG);
    let mut tag = [0u8; 4];
    for i in 0..4 {
        tag[i] = twice[i] ^ tag_stream[i];
    }
    Wrapped { twice, tag }
}

/// Reads the network key back out of a recording. Needs the device's key (from the key store) and
/// the hub's one-time key (which is on air in the same exchange).
pub fn unwrap(
    twice: &[u8; 16],
    one_time_key: &[u8; 16],
    device_key: &[u8; 16],
    sgtin: &[u8; 12],
    security_sequence: &[u8; 4],
) -> [u8; 16] {
    let once = xor(twice, &stream(device_key, sgtin, security_sequence, OUTER));
    xor(&once, &stream(one_time_key, sgtin, security_sequence, INNER))
}

/// Whether `device_key` together with this SGTIN and sequence number is the one that made `tag`.
/// This needs no one-time key, so it tells apart the right stored key from the wrong ones before
/// anything is unwrapped.
pub fn device_key_fits(
    twice: &[u8; 16],
    tag: &[u8; 4],
    device_key: &[u8; 16],
    sgtin: &[u8; 12],
    security_sequence: &[u8; 4],
) -> bool {
    let tag_stream = stream(device_key, sgtin, security_sequence, TAG);
    (0..4).all(|i| twice[i] ^ tag_stream[i] == tag[i])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic source of bytes, so the cases are the same every run.
    fn bytes<const N: usize>(state: &mut u64) -> [u8; N] {
        let mut out = [0u8; N];
        for b in out.iter_mut() {
            let mut x = *state;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            *state = x;
            *b = x.wrapping_mul(0x2545_F491_4F6C_DD1D).to_be_bytes()[0];
        }
        out
    }

    #[test]
    fn unwrapping_gives_the_network_key_back() {
        let mut s = 0x1234_5678_9abc_def1;
        for _ in 0..2000 {
            let network_key = bytes(&mut s);
            let one_time_key = bytes(&mut s);
            let device_key = bytes(&mut s);
            let sgtin = bytes(&mut s);
            let security_sequence = bytes(&mut s);

            let wrapped = wrap(&network_key, &one_time_key, &device_key, &sgtin, &security_sequence);
            let back = unwrap(&wrapped.twice, &one_time_key, &device_key, &sgtin, &security_sequence);

            assert_eq!(back, network_key);
            assert!(device_key_fits(&wrapped.twice, &wrapped.tag, &device_key, &sgtin, &security_sequence));
        }
    }

    #[test]
    fn a_wrong_device_key_does_not_fit() {
        let mut s = 0xdead_beef_cafe_babe;
        let network_key = bytes(&mut s);
        let one_time_key = bytes(&mut s);
        let device_key = bytes(&mut s);
        let sgtin = bytes(&mut s);
        let security_sequence = bytes(&mut s);
        let wrapped = wrap(&network_key, &one_time_key, &device_key, &sgtin, &security_sequence);

        let mut wrong = device_key;
        wrong[0] ^= 0x01;
        assert!(!device_key_fits(&wrapped.twice, &wrapped.tag, &wrong, &sgtin, &security_sequence));
    }

    #[test]
    fn the_counter_wraps_around() {
        let sequence = [0xFF, 0xFF, 0xFF, 0xFF];
        let sgtin = [0u8; 12];
        // 0xFFFFFFFF + 3 is 0x00000002 once it has wrapped.
        assert_eq!(&block(&sgtin, &sequence, INNER)[12..], &[0x00, 0x00, 0x00, 0x02]);
    }

    /// Proves the block step is ordinary AES-128 (the hub rolls its own, but it is FIPS-197 AES), so
    /// that what is wrapped here matches what the hub puts on air. Vector from FIPS-197, Appendix C.1.
    #[test]
    fn the_block_step_is_fips197_aes() {
        let key = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d,
            0x0e, 0x0f,
        ];
        let input = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let expected = [
            0x69, 0xc4, 0xe0, 0xd8, 0x6a, 0x7b, 0x04, 0x30, 0xd8, 0xcd, 0xb7, 0x80, 0x70, 0xb4,
            0xc5, 0x5a,
        ];
        let cipher = Aes128::new(&Array::from(key));
        let mut got = Array::from(input);
        cipher.encrypt_block(&mut got);
        let mut out = [0u8; 16];
        out.copy_from_slice(&got[..]);
        assert_eq!(out, expected);
    }
}
