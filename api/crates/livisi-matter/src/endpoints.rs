//! Which Matter endpoint a device has. Controllers remember endpoint numbers, so a device keeps
//! its number across restarts and a number is never handed to another device.

/// The first endpoint for a device; 0 is the node itself and 1 lists the bridged devices.
pub const FIRST_DEVICE_ENDPOINT: u16 = 2;

/// Everything ever assigned, as `(device id, endpoint)`.
pub type Assigned = Vec<(String, u16)>;

/// Keeps what was assigned and gives each device in `wanted` that has no endpoint yet the next free one.
pub fn assign(mut assigned: Assigned, wanted: &[String]) -> Assigned {
    for device in wanted {
        if assigned.iter().all(|(known, _)| known != device) {
            let next = assigned
                .iter()
                .map(|(_, endpoint)| endpoint + 1)
                .max()
                .unwrap_or(FIRST_DEVICE_ENDPOINT)
                .max(FIRST_DEVICE_ENDPOINT);
            assigned.push((device.clone(), next));
        }
    }
    assigned
}

pub fn endpoint_of(assigned: &Assigned, device: &str) -> Option<u16> {
    assigned
        .iter()
        .find(|(known, _)| known == device)
        .map(|(_, endpoint)| *endpoint)
}

/// One `device=endpoint` per line. Device ids of the SHC never contain `=` or a line break.
pub fn encode(assigned: &Assigned) -> Vec<u8> {
    assigned
        .iter()
        .map(|(device, endpoint)| format!("{device}={endpoint}\n"))
        .collect::<String>()
        .into_bytes()
}

/// Lines that do not parse are dropped: a damaged note must not stop the adapter.
pub fn decode(bytes: &[u8]) -> Assigned {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter_map(|line| {
            let (device, endpoint) = line.rsplit_once('=')?;
            let endpoint: u16 = endpoint.parse().ok()?;
            (endpoint >= FIRST_DEVICE_ENDPOINT && !device.is_empty())
                .then(|| (device.to_owned(), endpoint))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn new_devices_get_the_next_free_numbers_in_order() {
        let assigned = assign(Vec::new(), &ids(&["b", "a"]));
        assert_eq!(endpoint_of(&assigned, "b"), Some(2));
        assert_eq!(endpoint_of(&assigned, "a"), Some(3));
    }

    #[test]
    fn a_device_keeps_its_number_when_others_come_and_go() {
        let first = assign(Vec::new(), &ids(&["a", "b"]));
        let second = assign(first, &ids(&["b", "c"]));
        assert_eq!(endpoint_of(&second, "b"), Some(3));
        assert_eq!(endpoint_of(&second, "c"), Some(4));
    }

    #[test]
    fn a_number_is_not_given_to_another_device_after_its_device_was_removed() {
        let first = assign(Vec::new(), &ids(&["a"]));
        let second = assign(first, &ids(&["b"]));
        assert_eq!(endpoint_of(&second, "a"), Some(2));
        assert_eq!(endpoint_of(&second, "b"), Some(3));
    }

    #[test]
    fn what_is_written_is_read_back_and_damage_is_ignored() {
        let assigned = assign(Vec::new(), &ids(&["a", "b"]));
        assert_eq!(decode(&encode(&assigned)), assigned);
        assert_eq!(
            decode(b"a=2\nnonsense\nb=notanumber\nc=1\n=7\nd=3\n"),
            vec![("a".to_owned(), 2), ("d".to_owned(), 3)]
        );
    }
}
