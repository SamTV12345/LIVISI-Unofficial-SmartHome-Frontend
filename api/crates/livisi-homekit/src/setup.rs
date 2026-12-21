//! The QR code of the bridge. Apple Home opens its scanner when a person adds a device, so this
//! is what they need first; the code to type in is only the way out behind "More options".
//!
//! The payload and the hash were checked against HAP-NodeJS (`Accessory.setupURI`,
//! `CiaoAdvertiser.computeSetupHash`).

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use sha2::{Digest, Sha512};

use crate::mdns::Category;

const SETUP_ID_LENGTH: usize = 4;
const BASE36: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// The bit that says the bridge is reached over IP.
const SUPPORTS_IP: u64 = 1 << 28;
const CATEGORY_SHIFT: u32 = 31;
const PAYLOAD_LENGTH: usize = 9;
const MAX_VERSION: Version = Version::new(5);

/// Tells this bridge from others in the QR code and in mDNS. It follows from the device id, which
/// never changes, so bridges set up before there was a QR code have one as well.
pub fn setup_id(device_id: &str) -> String {
    Sha512::digest(format!("livisi-setup-id:{}", device_id.to_uppercase()))
        .iter()
        .take(SETUP_ID_LENGTH)
        .map(|byte| BASE36[usize::from(*byte) % BASE36.len()] as char)
        .collect()
}

/// The `sh` TXT record: how a controller finds the bridge whose QR code it has scanned.
pub fn setup_hash(setup_id: &str, device_id: &str) -> String {
    let digest = Sha512::digest(format!("{setup_id}{}", device_id.to_uppercase()));
    STANDARD.encode(&digest[..4])
}

/// The text of the QR code, `X-HM://...`; `None` when `setup_code` is not one.
pub fn setup_uri(setup_code: &str, category: Category, setup_id: &str) -> Option<String> {
    let code: u64 = setup_code.replace('-', "").parse().ok()?;
    let mut rest = code | SUPPORTS_IP | (category as u64) << CATEGORY_SHIFT;
    let mut payload = [b'0'; PAYLOAD_LENGTH];
    for digit in payload.iter_mut().rev() {
        *digit = BASE36[(rest % 36) as usize];
        rest /= 36;
    }
    Some(format!(
        "X-HM://{}{setup_id}",
        String::from_utf8_lossy(&payload)
    ))
}

/// The side length of the QR code of `text` and its modules, row by row; `true` is dark.
pub fn qr_modules(text: &str) -> Option<(u32, Vec<bool>)> {
    let mut scratch = [0; MAX_VERSION.buffer_len()];
    let mut out = [0; MAX_VERSION.buffer_len()];
    let qr = QrCode::encode_text(
        text,
        &mut scratch,
        &mut out,
        QrCodeEcc::Quartile,
        Version::MIN,
        MAX_VERSION,
        None,
        true,
    )
    .ok()?;
    let size = qr.size();
    let modules = (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .map(|(x, y)| qr.get_module(x, y))
        .collect();
    Some((size as u32, modules))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uri_is_the_one_hap_nodejs_makes() {
        for (code, uri) in [
            ("349-71-232", "X-HM://00241R42OAB12"),
            ("000-00-001", "X-HM://0023GXK3LAB12"),
            ("999-99-998", "X-HM://00254GWLAAB12"),
        ] {
            assert_eq!(
                setup_uri(code, Category::Bridge, "AB12").as_deref(),
                Some(uri)
            );
        }
        assert_eq!(setup_uri("kein Code", Category::Bridge, "AB12"), None);
    }

    #[test]
    fn the_hash_is_the_one_hap_nodejs_makes() {
        assert_eq!(setup_hash("AB12", "11:22:33:44:55:aa"), "Wj2fiA==");
    }

    #[test]
    fn the_setup_id_stays_the_same_and_has_four_characters() {
        let id = setup_id("11:22:33:44:55:66");
        assert_eq!(id, setup_id("11:22:33:44:55:66"));
        assert_ne!(id, setup_id("11:22:33:44:55:67"));
        assert_eq!(id.len(), SETUP_ID_LENGTH);
        assert!(id.bytes().all(|byte| BASE36.contains(&byte)));
    }

    #[test]
    fn the_qr_code_is_a_square_with_the_finder_pattern_in_its_corner() {
        let uri = setup_uri("349-71-232", Category::Bridge, "AB12").unwrap();
        let (size, modules) = qr_modules(&uri).unwrap();
        assert_eq!(modules.len(), (size * size) as usize);
        assert!(modules[..7].iter().all(|dark| *dark));
        assert!(!modules[7]);
    }
}
