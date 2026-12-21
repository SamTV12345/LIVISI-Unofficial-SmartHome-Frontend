//! The two numbers Apple Home relies on to recognise what it already knows: the accessory id
//! (`aid`) of each device, and the configuration number (`c#`) that tells it to read the
//! accessories again.

/// The first `aid` for a device; 1 is the bridge itself.
const FIRST_DEVICE_AID: u64 = 2;

/// HAP allows 1 to 65535 for the configuration number and starts over at 1 after that.
const MAX_CONFIG_NUMBER: u32 = 65535;

/// Everything ever assigned, as `(device id, aid)`. Apple Home keeps rooms, names and automations
/// by `aid`, so a device keeps its number and a number is never handed to another device.
pub type Assigned = Vec<(String, u64)>;

/// Keeps what was assigned and gives each device in `wanted` that has no `aid` yet the next one.
pub fn assign<'a>(mut assigned: Assigned, wanted: impl Iterator<Item = &'a str>) -> Assigned {
    for device in wanted {
        if aid_of(&assigned, device).is_none() {
            let next = assigned
                .iter()
                .map(|(_, aid)| aid + 1)
                .max()
                .unwrap_or(FIRST_DEVICE_AID);
            assigned.push((device.to_owned(), next));
        }
    }
    assigned
}

pub fn aid_of(assigned: &Assigned, device: &str) -> Option<u64> {
    assigned
        .iter()
        .find(|(known, _)| known == device)
        .map(|(_, aid)| *aid)
}

/// One `device=aid` per line. Device ids of the SHC never contain `=` or a line break.
pub fn encode_aids(assigned: &Assigned) -> Vec<u8> {
    assigned
        .iter()
        .map(|(device, aid)| format!("{device}={aid}\n"))
        .collect::<String>()
        .into_bytes()
}

/// Lines that do not parse are dropped: a damaged note must not stop the adapter.
pub fn decode_aids(bytes: &[u8]) -> Assigned {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| {
            let (device, aid) = line.rsplit_once('=')?;
            let aid: u64 = aid.parse().ok()?;
            ((FIRST_DEVICE_AID..u64::MAX).contains(&aid) && !device.is_empty())
                .then(|| (device.to_owned(), aid))
        })
        .collect()
}

/// The configuration number together with what it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    pub number: u32,
    fingerprint: String,
}

impl Configuration {
    /// The configuration for `fingerprint`: the kept one while nothing changed, else the next.
    pub fn following(kept: Option<Self>, fingerprint: &str) -> Self {
        let number = match kept {
            Some(kept) if kept.fingerprint == fingerprint => return kept,
            Some(kept) if kept.number < MAX_CONFIG_NUMBER => kept.number + 1,
            _ => 1,
        };
        Self {
            number,
            fingerprint: fingerprint.to_owned(),
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        format!("{}\n{}", self.number, self.fingerprint).into_bytes()
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (number, fingerprint) = std::str::from_utf8(bytes).ok()?.split_once('\n')?;
        let number = number.parse().ok()?;
        (1..=MAX_CONFIG_NUMBER).contains(&number).then(|| Self {
            number,
            fingerprint: fingerprint.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_keeps_its_aid_when_others_come_and_go() {
        let first = assign(Vec::new(), ["b", "c"].into_iter());
        let second = assign(first, ["a", "c"].into_iter());
        assert_eq!(aid_of(&second, "c"), Some(3));
        assert_eq!(aid_of(&second, "a"), Some(4), "the aid of b is not reused");
    }

    #[test]
    fn aids_are_read_back_and_damage_is_ignored() {
        let assigned = assign(Vec::new(), ["a", "b"].into_iter());
        assert_eq!(decode_aids(&encode_aids(&assigned)), assigned);
        assert_eq!(
            decode_aids(b"a=2\nnonsense\n=5\nb=1\nc=x\n"),
            [("a".to_owned(), 2)]
        );
    }

    #[test]
    fn the_configuration_number_grows_only_with_a_change() {
        let first = Configuration::following(None, "x");
        assert_eq!(first.number, 1);
        let same = Configuration::following(Some(first.clone()), "x");
        assert_eq!(same, first);
        let changed = Configuration::following(Some(same), "y");
        assert_eq!(changed.number, 2);
        assert_eq!(Configuration::decode(&changed.encode()), Some(changed));
    }

    #[test]
    fn the_configuration_number_starts_over_at_its_limit() {
        let last = Configuration::decode(b"65535\nx").unwrap();
        assert_eq!(Configuration::following(Some(last), "y").number, 1);
        assert_eq!(Configuration::decode(b"65536\nx"), None);
    }
}
