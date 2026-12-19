//! TLV8 (Type-Length-Value) encoding/decoding: the wire format HAP uses for pairing messages and
//! accessory configuration. Ported from `homebridge/HAP-NodeJS`'s `src/lib/util/tlv.ts`, matched
//! test-for-test against its `tlv.spec.ts` - getting this framing subtly wrong breaks every later
//! step (pairing, configuration) in ways that are hard to connect back to this layer.
//!
//! One simplification versus the JS original: `rust`'s `u64` holds every value up to `2^64 - 1`
//! exactly, so there is no analogue of the JS split between a `number`-based codec (loses
//! precision above `2^53`) and a `bigint`-based one (exact). A single, always-exact set of
//! functions covers both here.

use std::collections::BTreeMap;

use thiserror::Error;

const EMPTY_TLV_TYPE: u8 = 0x00;
const MAX_FRAGMENT_LEN: usize = 255;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TlvError {
    #[error("TLV decode failure: incomplete type/length header")]
    IncompleteHeader,
    #[error("TLV decode failure: declared length {declared} exceeds remaining buffer {remaining}")]
    DeclaredLengthExceedsBuffer { declared: usize, remaining: usize },
    #[error(
        "Found duplicated tlv entry with type {type_} and length {length} \
         (last item was delimiter: {last_item_was_delimiter}, last type: {last_type:?}, last length: {last_length:?})"
    )]
    DuplicateEntry {
        type_: u8,
        length: usize,
        last_item_was_delimiter: bool,
        last_type: Option<u8>,
        last_length: Option<usize>,
    },
    #[error(
        "Error parsing tlv list: encountered an entry before the list's first start-of-entry type"
    )]
    UninitializedListEntry,
    #[error("Can't read a variable-size unsigned integer from {0} bytes")]
    InvalidVariableUintWidth(usize),
}

/// One value to TLV8-encode. Covers what `tlv.ts`'s `encode` coerces its `data` argument into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encodable {
    Byte(u8),
    Bytes(Vec<u8>),
    Str(String),
    /// Several values of the same type, written as separate, `0x00`-delimited entries - the
    /// counterpart of passing a JS array as `data`.
    List(Vec<Encodable>),
}

impl From<u8> for Encodable {
    fn from(value: u8) -> Self {
        Encodable::Byte(value)
    }
}

impl From<Vec<u8>> for Encodable {
    fn from(value: Vec<u8>) -> Self {
        Encodable::Bytes(value)
    }
}

impl From<&[u8]> for Encodable {
    fn from(value: &[u8]) -> Self {
        Encodable::Bytes(value.to_vec())
    }
}

impl From<String> for Encodable {
    fn from(value: String) -> Self {
        Encodable::Str(value)
    }
}

impl From<&str> for Encodable {
    fn from(value: &str) -> Self {
        Encodable::Str(value.to_owned())
    }
}

/// Encodes one or more `(type, value)` pairs as TLV8, in order - the counterpart of `tlv.ts`'s
/// variadic `encode(type, data, type, data, ...)` form.
pub fn encode(entries: &[(u8, Encodable)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (type_, value) in entries {
        encode_one(*type_, value, &mut out);
    }
    out
}

fn encode_one(type_: u8, value: &Encodable, out: &mut Vec<u8>) {
    match value {
        Encodable::Byte(byte) => encode_fragmented(type_, &[*byte], out),
        Encodable::Bytes(bytes) => encode_fragmented(type_, bytes, out),
        Encodable::Str(string) => encode_fragmented(type_, string.as_bytes(), out),
        Encodable::List(items) => {
            if items.is_empty() {
                out.push(type_);
                out.push(0);
                return;
            }
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(EMPTY_TLV_TYPE);
                    out.push(0);
                }
                encode_one(type_, item, out);
            }
        }
    }
}

/// Writes `data` as one TLV entry, split into `255`-byte fragments of the same type if needed -
/// a single logical value re-assembled by `decode`/`decode_with_lists`.
fn encode_fragmented(type_: u8, data: &[u8], out: &mut Vec<u8>) {
    if data.is_empty() {
        out.push(type_);
        out.push(0);
        return;
    }
    for chunk in data.chunks(MAX_FRAGMENT_LEN) {
        out.push(type_);
        out.push(chunk.len() as u8);
        out.extend_from_slice(chunk);
    }
}

/// Decodes a TLV8 buffer. Entries sharing a type are concatenated in order - this does not
/// distinguish a fragmented value from a list of values of the same type; use
/// [`decode_with_lists`] when that distinction matters.
pub fn decode(buffer: &[u8]) -> Result<BTreeMap<u8, Vec<u8>>, TlvError> {
    let mut objects: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    let mut left = buffer.len();
    let mut index = 0usize;

    while left > 0 {
        if left < 2 {
            return Err(TlvError::IncompleteHeader);
        }
        let type_ = buffer[index];
        let length = buffer[index + 1] as usize;
        index += 2;
        left -= 2;

        if length > left {
            return Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: length,
                remaining: left,
            });
        }

        let data = &buffer[index..index + length];
        objects.entry(type_).or_default().extend_from_slice(data);

        index += length;
        left -= length;
    }

    Ok(objects)
}

/// A decoded entry: either one value, or - when the entries of that type were separated by the
/// `0x00` delimiter - several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlvEntry {
    Single(Vec<u8>),
    List(Vec<Vec<u8>>),
}

/// Decodes a TLV8 buffer, properly reassembling entries split across multiple fragments (over
/// 255 bytes) and properly separating a delimiter-separated list of same-type entries from a
/// single fragmented one.
pub fn decode_with_lists(buffer: &[u8]) -> Result<BTreeMap<u8, TlvEntry>, TlvError> {
    let mut result: BTreeMap<u8, TlvEntry> = BTreeMap::new();

    let mut left = buffer.len();
    let mut index = 0usize;

    let mut last_type: Option<u8> = None;
    let mut last_length: Option<usize> = None;
    let mut last_item_was_delimiter = false;

    while left > 0 {
        if left < 2 {
            return Err(TlvError::IncompleteHeader);
        }
        let type_ = buffer[index];
        let length = buffer[index + 1] as usize;
        index += 2;
        left -= 2;

        if length > left {
            return Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: length,
                remaining: left,
            });
        }

        let data = &buffer[index..index + length];
        index += length;
        left -= length;

        if type_ == EMPTY_TLV_TYPE && length == 0 {
            last_item_was_delimiter = true;
            continue;
        }

        match result.get_mut(&type_) {
            None => {
                result.insert(type_, TlvEntry::Single(data.to_vec()));
            }
            Some(existing) => {
                if last_item_was_delimiter && last_type == Some(type_) {
                    // A new, delimiter-separated list item.
                    match existing {
                        TlvEntry::List(items) => items.push(data.to_vec()),
                        TlvEntry::Single(single) => {
                            let previous = std::mem::take(single);
                            *existing = TlvEntry::List(vec![previous, data.to_vec()]);
                        }
                    }
                } else if last_type == Some(type_) && last_length == Some(MAX_FRAGMENT_LEN) {
                    // The previous entry was a maximal (255-byte) fragment: this continues it.
                    match existing {
                        TlvEntry::List(items) => {
                            if let Some(last) = items.last_mut() {
                                last.extend_from_slice(data);
                            }
                        }
                        TlvEntry::Single(single) => single.extend_from_slice(data),
                    }
                } else {
                    return Err(TlvError::DuplicateEntry {
                        type_,
                        length,
                        last_item_was_delimiter,
                        last_type,
                        last_length,
                    });
                }
            }
        }

        last_type = Some(type_);
        last_length = Some(length);
        last_item_was_delimiter = false;
    }

    Ok(result)
}

/// Parses a concatenated TLV8 list of entries, such as the list of pairings returned by
/// `List Pairings`: every time `entry_start_id` is seen, a new entry begins.
pub fn decode_list(
    data: &[u8],
    entry_start_id: u8,
) -> Result<Vec<BTreeMap<u8, Vec<u8>>>, TlvError> {
    let mut result = Vec::new();
    let mut objects: Option<BTreeMap<u8, Vec<u8>>> = None;

    let mut left = data.len();
    let mut index = 0usize;

    while left > 0 {
        if left < 2 {
            return Err(TlvError::IncompleteHeader);
        }
        let type_ = data[index];
        let length = data[index + 1] as usize;

        if length > left - 2 {
            return Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: length,
                remaining: left - 2,
            });
        }
        let value = &data[index + 2..index + 2 + length];

        if type_ == entry_start_id {
            if let Some(finished) = objects.take() {
                result.push(finished);
            }
            objects = Some(BTreeMap::new());
        }

        let Some(current) = objects.as_mut() else {
            return Err(TlvError::UninitializedListEntry);
        };
        current.entry(type_).or_default().extend_from_slice(value);

        index += 2 + length;
        left -= 2 + length;
    }

    if let Some(finished) = objects {
        result.push(finished);
    }

    Ok(result)
}

/// Writes `value` as an 8-byte little-endian integer.
pub fn write_u64_le(value: u64) -> [u8; 8] {
    value.to_le_bytes()
}

/// Reads an 8-byte little-endian integer.
pub fn read_u64_le(buffer: &[u8; 8]) -> u64 {
    u64::from_le_bytes(*buffer)
}

/// Writes `value` as an unsigned little-endian integer in the fewest of `1`, `2`, `4` or `8`
/// bytes that hold it.
pub fn write_variable_uint(value: u64) -> Vec<u8> {
    if value <= u8::MAX as u64 {
        vec![value as u8]
    } else if value <= u16::MAX as u64 {
        (value as u16).to_le_bytes().to_vec()
    } else if value <= u32::MAX as u64 {
        (value as u32).to_le_bytes().to_vec()
    } else {
        value.to_le_bytes().to_vec()
    }
}

/// Reads a little-endian integer written by [`write_variable_uint`]. `buffer` must have exactly
/// one of the widths that function writes: `1`, `2`, `4` or `8` bytes.
pub fn read_variable_uint(buffer: &[u8]) -> Result<u64, TlvError> {
    match buffer.len() {
        1 => Ok(buffer[0] as u64),
        2 => Ok(u16::from_le_bytes(buffer.try_into().unwrap()) as u64),
        4 => Ok(u32::from_le_bytes(buffer.try_into().unwrap()) as u64),
        8 => Ok(u64::from_le_bytes(buffer.try_into().unwrap())),
        other => Err(TlvError::InvalidVariableUintWidth(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn from_hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn encode_simple_integer() {
        assert_eq!(hex(&encode(&[(1, 42u8.into())])), "01012a");
    }

    #[test]
    fn encode_simple_string() {
        let encoded = encode(&[(2, "Hello World!".into())]);
        assert_eq!(hex(&encoded), format!("020c{}", hex(b"Hello World!")));
    }

    #[test]
    fn encode_simple_string_as_bytes() {
        let encoded = encode(&[(3, b"Hello World!".to_vec().into())]);
        assert_eq!(hex(&encoded), format!("030c{}", hex(b"Hello World!")));
    }

    #[test]
    fn encode_tlv_list() {
        let list = Encodable::List(vec![
            1u8.into(),
            2u8.into(),
            3u8.into(),
            4u8.into(),
            5u8.into(),
        ]);
        let encoded = encode(&[(4, list)]);
        assert_eq!(
            hex(&encoded),
            "040101".to_owned()
                + "0000"
                + "040102"
                + "0000"
                + "040103"
                + "0000"
                + "040104"
                + "0000"
                + "040105"
        );
    }

    #[test]
    fn encode_single_value_tlv_list() {
        let list = Encodable::List(vec![1u8.into()]);
        assert_eq!(hex(&encode(&[(5, list)])), "050101");
    }

    #[test]
    fn encode_empty_tlv_list() {
        let list = Encodable::List(vec![]);
        assert_eq!(hex(&encode(&[(6, list)])), "0600");
    }

    #[test]
    fn long_buffers_are_split() {
        let fill = [1u8, 2, 3];
        let mut buffer = Vec::with_capacity(615);
        while buffer.len() < 615 {
            buffer.extend_from_slice(&fill);
        }
        buffer.truncate(615);

        let encoded = encode(&[(0x01, buffer.clone().into())]);
        let mut expected = String::new();
        expected.push_str("01ff");
        expected.push_str(&hex(&buffer[0..255]));
        expected.push_str("01ff");
        expected.push_str(&hex(&buffer[255..510]));
        expected.push_str("0169");
        expected.push_str(&hex(&buffer[510..615]));
        assert_eq!(hex(&encoded), expected);
    }

    #[test]
    fn encode_several_pairs_in_one_call() {
        let encoded = encode(&[(0x01, 1u8.into()), (0x02, 2u8.into()), (0x03, 3u8.into())]);
        assert_eq!(hex(&encoded), "010101020102030103");
    }

    #[test]
    fn decode_single_element() {
        let decoded = decode(&from_hex("010101")).unwrap();
        assert_eq!(decoded.get(&1), Some(&vec![0x01]));
    }

    #[test]
    fn decode_multiple_elements() {
        let decoded = decode(&from_hex("010101020102030103")).unwrap();
        assert_eq!(decoded.get(&1), Some(&vec![0x01]));
        assert_eq!(decoded.get(&2), Some(&vec![0x02]));
        assert_eq!(decoded.get(&3), Some(&vec![0x03]));
    }

    #[test]
    fn decode_concatenates_multiple_elements_of_the_same_type() {
        let decoded = decode(&from_hex("010101010102010103")).unwrap();
        assert_eq!(decoded.get(&1), Some(&vec![0x01, 0x02, 0x03]));
    }

    #[test]
    fn decode_rejects_truncated_header() {
        assert_eq!(decode(&from_hex("01")), Err(TlvError::IncompleteHeader));
    }

    #[test]
    fn decode_rejects_declared_length_past_the_buffer() {
        assert_eq!(
            decode(&from_hex("01050102")),
            Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: 5,
                remaining: 2
            })
        );
    }

    #[test]
    fn decode_accepts_a_valid_zero_length_entry() {
        assert!(decode(&from_hex("0100")).is_ok());
    }

    #[test]
    fn decode_with_lists_single_element() {
        let decoded = decode_with_lists(&from_hex("010101")).unwrap();
        assert_eq!(decoded.get(&1), Some(&TlvEntry::Single(vec![0x01])));
    }

    #[test]
    fn decode_with_lists_reassembles_a_split_entry() {
        let mut content = from_hex("01ff");
        content.extend(std::iter::repeat_n(b'A', 255));
        content.extend(from_hex("0102"));
        content.extend(std::iter::repeat_n(b'A', 2));

        let decoded = decode_with_lists(&content).unwrap();
        assert_eq!(
            decoded.get(&1),
            Some(&TlvEntry::Single(std::iter::repeat_n(b'A', 257).collect()))
        );
    }

    #[test]
    fn decode_with_lists_decodes_a_list_of_entries() {
        let content = from_hex(
            &("010101".to_owned() + "0000" + "010102" + "0000" + "010103" + "0000" + "010104"),
        );
        let decoded = decode_with_lists(&content).unwrap();
        assert_eq!(
            decoded.get(&1),
            Some(&TlvEntry::List(vec![
                vec![0x01],
                vec![0x02],
                vec![0x03],
                vec![0x04]
            ]))
        );
    }

    #[test]
    fn decode_with_lists_decodes_a_list_where_some_entries_are_split() {
        let mut content = from_hex("01010b000001010c0000");
        content.extend(from_hex("01ff"));
        content.extend(std::iter::repeat_n(b'A', 255));
        content.extend(from_hex("0102"));
        content.extend(std::iter::repeat_n(b'A', 2));

        let decoded = decode_with_lists(&content).unwrap();
        let TlvEntry::List(items) = decoded.get(&1).unwrap() else {
            panic!("expected a list");
        };
        assert_eq!(items[0], vec![0x0b]);
        assert_eq!(items[1], vec![0x0c]);
        assert_eq!(
            items[2],
            std::iter::repeat_n(b'A', 257).collect::<Vec<u8>>()
        );
    }

    #[test]
    fn decode_with_lists_rejects_unseparated_duplicate_entries() {
        assert!(decode_with_lists(&from_hex("01010a01010b")).is_err());
    }

    #[test]
    fn decode_with_lists_rejects_declared_length_past_the_buffer() {
        assert_eq!(
            decode_with_lists(&from_hex("010aaa")),
            Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: 10,
                remaining: 1
            })
        );
    }

    #[test]
    fn decode_with_lists_rejects_a_trailing_incomplete_header() {
        assert_eq!(
            decode_with_lists(&from_hex("0101aa02")),
            Err(TlvError::IncompleteHeader)
        );
    }

    #[test]
    fn decode_list_rejects_a_value_shorter_than_its_declared_length() {
        assert_eq!(
            decode_list(&from_hex("0105aa"), 0x01),
            Err(TlvError::DeclaredLengthExceedsBuffer {
                declared: 5,
                remaining: 1
            })
        );
    }

    #[test]
    fn decode_list_rejects_a_type_byte_without_a_length_byte() {
        assert_eq!(
            decode_list(&from_hex("0101aa02"), 0x01),
            Err(TlvError::IncompleteHeader)
        );
    }

    #[test]
    fn decode_list_simple_concatenated_list() {
        let decoded = decode_list(&from_hex("010101010102010103010104"), 0x01).unwrap();
        let values: Vec<u8> = decoded.iter().map(|entry| entry[&1][0]).collect();
        assert_eq!(values, vec![0x01, 0x02, 0x03, 0x04]);
        assert_eq!(decoded.len(), 4);
    }

    #[test]
    fn decode_list_with_multiple_tlv_entries_per_item() {
        let decoded = decode_list(&from_hex("01010102010a01010202010b"), 0x01).unwrap();
        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0][&1], vec![0x01]);
        assert_eq!(decoded[0][&2], vec![0x0a]);
        assert_eq!(decoded[1][&1], vec![0x02]);
        assert_eq!(decoded[1][&2], vec![0x0b]);
    }

    #[test]
    fn decode_list_concatenates_multiple_entries_of_the_same_value() {
        let decoded = decode_list(&from_hex("01010102010a02010b"), 0x01).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0][&1], vec![0x01]);
        assert_eq!(decoded[0][&2], vec![0x0a, 0x0b]);
    }

    #[test]
    fn decode_list_rejects_an_entry_before_the_first_start_of_entry_type() {
        assert_eq!(
            decode_list(&from_hex("020101"), 0x01),
            Err(TlvError::UninitializedListEntry)
        );
    }

    #[test]
    fn write_u64_le_round_trips_exactly() {
        let cases: &[(u64, &str)] = &[
            (0, "0000000000000000"),
            (1, "0100000000000000"),
            (255, "ff00000000000000"),
            (1u64 << 32, "0000000001000000"),
            ((1u64 << 53) - 1, "ffffffffffff1f00"),
            (1u64 << 53, "0000000000002000"),
            ((1u64 << 53) + 1, "0100000000002000"),
            (1u64 << 63, "0000000000000080"),
            (u64::MAX, "ffffffffffffffff"),
        ];
        for (value, expected_hex) in cases {
            let written = write_u64_le(*value);
            assert_eq!(hex(&written), *expected_hex, "writing {value}");
            assert_eq!(read_u64_le(&written), *value, "reading back {value}");
        }
    }

    #[test]
    fn variable_uint_round_trips_in_the_fewest_bytes() {
        let cases: &[(u64, &str)] = &[
            (255, "ff"),
            (256, "0001"),
            (65535, "ffff"),
            (65536, "00000100"),
            (u32::MAX as u64, "ffffffff"),
            (1u64 << 32, "0000000001000000"),
            ((1u64 << 53) + 1, "0100000000002000"),
            (u64::MAX, "ffffffffffffffff"),
        ];
        for (value, expected_hex) in cases {
            let written = write_variable_uint(*value);
            assert_eq!(hex(&written), *expected_hex, "writing {value}");
            assert_eq!(
                read_variable_uint(&written).unwrap(),
                *value,
                "reading back {value}"
            );
        }
    }

    #[test]
    fn variable_uint_matches_the_jump_at_each_width_boundary() {
        let buffer8 = write_variable_uint(128);
        assert_eq!(buffer8.len(), 1);
        assert_eq!(read_variable_uint(&buffer8).unwrap(), 128);

        let buffer16 = write_variable_uint(512);
        assert_eq!(buffer16.len(), 2);
        assert_eq!(read_variable_uint(&buffer16).unwrap(), 512);

        let buffer32 = write_variable_uint(70_000);
        assert_eq!(buffer32.len(), 4);
        assert_eq!(read_variable_uint(&buffer32).unwrap(), 70_000);

        let buffer64 = write_variable_uint(2 * 0xFFFF_FFFFu64);
        assert_eq!(buffer64.len(), 8);
        assert_eq!(hex(&buffer64), "feffffff01000000");
        assert_eq!(read_variable_uint(&buffer64).unwrap(), 2 * 0xFFFF_FFFF);
    }

    #[test]
    fn read_variable_uint_rejects_a_width_it_never_writes() {
        assert_eq!(
            read_variable_uint(&[0u8; 3]),
            Err(TlvError::InvalidVariableUintWidth(3))
        );
    }
}
