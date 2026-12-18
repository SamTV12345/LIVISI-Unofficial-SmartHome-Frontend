//! The pairing code of this node. It is made once, at random, and kept; nobody ships a code
//! that is the same on every installation.

/// Codes the Matter specification forbids because they are too easy to guess.
const FORBIDDEN: [u32; 12] = [
    0, 11111111, 22222222, 33333333, 44444444, 55555555, 66666666, 77777777, 88888888, 99999999,
    12345678, 87654321,
];

const MAX_PASSCODE: u32 = 99_999_998;
const MAX_DISCRIMINATOR: u16 = 0x0FFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pairing {
    pub passcode: u32,
    pub discriminator: u16,
}

impl Pairing {
    /// Makes a pairing from two random numbers; the numbers are brought into the allowed range.
    pub fn from_random(passcode: u32, discriminator: u16) -> Self {
        let mut passcode = 1 + passcode % MAX_PASSCODE;
        while FORBIDDEN.contains(&passcode) {
            passcode += 1;
        }
        Self {
            passcode,
            discriminator: discriminator & MAX_DISCRIMINATOR,
        }
    }

    fn valid(self) -> bool {
        (1..=MAX_PASSCODE).contains(&self.passcode)
            && !FORBIDDEN.contains(&self.passcode)
            && self.discriminator <= MAX_DISCRIMINATOR
    }

    pub fn encode(self) -> Vec<u8> {
        format!("{}:{}", self.passcode, self.discriminator).into_bytes()
    }

    /// `None` for anything that is not a valid stored pairing, so a new one is made.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;
        let (passcode, discriminator) = text.split_once(':')?;
        let pairing = Self {
            passcode: passcode.parse().ok()?,
            discriminator: discriminator.parse().ok()?,
        };
        pairing.valid().then_some(pairing)
    }

    /// The code as people type it: eight digits.
    pub fn manual_digits(self) -> String {
        format!("{:08}", self.passcode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_random_number_always_ends_up_as_an_allowed_passcode() {
        for random in [0, 1, 11111110, 12345677, 87654320, MAX_PASSCODE, u32::MAX] {
            let pairing = Pairing::from_random(random, u16::MAX);
            assert!(pairing.valid(), "{random} gave {pairing:?}");
        }
    }

    #[test]
    fn the_forbidden_codes_are_skipped() {
        assert_eq!(Pairing::from_random(11111110, 0).passcode, 11111112);
        assert_eq!(Pairing::from_random(12345677, 0).passcode, 12345679);
    }

    #[test]
    fn a_stored_pairing_is_read_back_and_a_damaged_one_is_refused() {
        let pairing = Pairing::from_random(4242, 777);
        assert_eq!(Pairing::decode(&pairing.encode()), Some(pairing));
        assert_eq!(Pairing::decode(b"20202021"), None);
        assert_eq!(Pairing::decode(b"00000000:5"), None);
        assert_eq!(Pairing::decode(b"12345678:5"), None);
        assert_eq!(Pairing::decode(b"5:4096"), None);
        assert_eq!(Pairing::decode(&[0xff, 0xfe]), None);
    }

    #[test]
    fn the_manual_code_has_eight_digits() {
        assert_eq!(Pairing::from_random(41, 0).manual_digits(), "00000042");
    }
}
