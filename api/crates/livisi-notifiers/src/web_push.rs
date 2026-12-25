//! Web push: a message through the push service of the browser's maker, which cannot read it.
//! RFC 8030 (delivery), 8188 and 8291 (encryption), 8292 (who sent it).

use async_trait::async_trait;
use aws_lc_rs::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::agreement::{ECDH_P256, EphemeralPrivateKey, UnparsedPublicKey, agree_ephemeral};
use aws_lc_rs::error::Unspecified;
use aws_lc_rs::hkdf::{HKDF_SHA256, KeyType, Salt};
use aws_lc_rs::rand::{SystemRandom, fill};
use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD as BASE64;
use livisi_notifications::application::{PushSender, SendError};
use livisi_notifications::domain::PushDevice;
use reqwest::{StatusCode, Url};
use serde_json::json;

/// Whom a push service can turn to if something is wrong with the messages.
const CONTACT: &str = "https://github.com/SamTV12345/LIVISI-Unofficial-SmartHome-Frontend";
/// How long a phone may be off and still get the message.
const KEEP_SECONDS: u32 = 24 * 60 * 60;
/// At most 24 hours are allowed.
const TOKEN_HOURS: i64 = 12;
const RECORD_SIZE: u32 = 4096;

/// The [`PushSender`] port.
pub struct WebPush {
    client: reqwest::Client,
}

impl WebPush {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: crate::client()?,
        })
    }
}

fn key_pair(key: &str) -> Result<EcdsaKeyPair, String> {
    let pkcs8 = BASE64
        .decode(key)
        .map_err(|err| format!("The push key is damaged: {err}"))?;
    EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &pkcs8)
        .map_err(|err| format!("The push key is damaged: {err}"))
}

#[async_trait]
impl PushSender for WebPush {
    fn new_key(&self) -> Result<String, String> {
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
            .map(|key| BASE64.encode(key))
            .map_err(|_| "Could not make a push key".to_owned())
    }

    fn public_key(&self, key: &str) -> Result<String, String> {
        Ok(BASE64.encode(key_pair(key)?.public_key()))
    }

    async fn send(
        &self,
        key: &str,
        device: &PushDevice,
        title: &str,
        text: &str,
    ) -> Result<(), SendError> {
        let authorization = authorization(key, &device.endpoint, chrono::Utc::now().timestamp())
            .map_err(SendError::Permanent)?;
        let message = json!({"title": title, "text": text}).to_string();
        let body = encrypt(device, message.as_bytes()).map_err(SendError::Permanent)?;
        let response = self
            .client
            .post(&device.endpoint)
            .header("Authorization", authorization)
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("TTL", KEEP_SECONDS)
            .header("Urgency", "high")
            .body(body)
            .send()
            .await
            // The address of the device stays out of the log.
            .map_err(|err| {
                SendError::Retryable(format!(
                    "The push service did not answer: {}",
                    err.without_url()
                ))
            })?;
        let status = response.status();
        match status {
            _ if status.is_success() => Ok(()),
            StatusCode::NOT_FOUND | StatusCode::GONE => Err(SendError::Gone),
            _ if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS => Err(
                SendError::Retryable(format!("The push service answered {status}.")),
            ),
            _ => Err(SendError::Permanent(format!(
                "The push service answered {status}."
            ))),
        }
    }
}

/// RFC 8292: a signed token for this one push service.
fn authorization(key: &str, endpoint: &str, now: i64) -> Result<String, String> {
    let audience = Url::parse(endpoint)
        .map_err(|err| format!("The device has no valid address: {err}"))?
        .origin()
        .ascii_serialization();
    let key = key_pair(key)?;
    let claims = json!({"aud": audience, "exp": now + TOKEN_HOURS * 3600, "sub": CONTACT});
    let content = [
        json!({"typ": "JWT", "alg": "ES256"}).to_string(),
        claims.to_string(),
    ]
    .map(|part| BASE64.encode(part))
    .join(".");
    let signature = key
        .sign(&SystemRandom::new(), content.as_bytes())
        .map_err(|_| "Could not sign for the push service".to_owned())?;
    Ok(format!(
        "vapid t={content}.{}, k={}",
        BASE64.encode(signature),
        BASE64.encode(key.public_key())
    ))
}

fn encrypt(device: &PushDevice, message: &[u8]) -> Result<Vec<u8>, String> {
    // Some browsers pad their keys and some do not.
    let decode = |text: &str| BASE64.decode(text.trim_end_matches('='));
    let (Ok(theirs), Ok(auth)) = (decode(&device.p256dh), decode(&device.auth)) else {
        return Err("The device has no valid keys.".into());
    };
    let failed = |_: Unspecified| "Could not encrypt for the device".to_owned();
    let mut salt = [0; 16];
    fill(&mut salt).map_err(failed)?;
    let own = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).map_err(failed)?;
    let public = own.compute_public_key().map_err(failed)?;
    agree_ephemeral(
        own,
        UnparsedPublicKey::new(&ECDH_P256, &theirs),
        Unspecified,
        |secret| seal(secret, &auth, &theirs, public.as_ref(), &salt, message),
    )
    .map_err(failed)
}

struct Length(usize);

impl KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}

fn derive<const N: usize>(
    salt: &[u8],
    secret: &[u8],
    info: &[&[u8]],
) -> Result<[u8; N], Unspecified> {
    let mut derived = [0; N];
    Salt::new(HKDF_SHA256, salt)
        .extract(secret)
        .expand(info, Length(N))?
        .fill(&mut derived)?;
    Ok(derived)
}

/// RFC 8291, section 3.4, as a single record of RFC 8188.
fn seal(
    secret: &[u8],
    auth: &[u8],
    theirs: &[u8],
    ours: &[u8],
    salt: &[u8; 16],
    message: &[u8],
) -> Result<Vec<u8>, Unspecified> {
    let input: [u8; 32] = derive(auth, secret, &[b"WebPush: info\0", theirs, ours])?;
    let key: [u8; 16] = derive(salt, &input, &[b"Content-Encoding: aes128gcm\0"])?;
    let nonce: [u8; 12] = derive(salt, &input, &[b"Content-Encoding: nonce\0"])?;

    // The 2 marks the last record.
    let mut record = [message, &[2]].concat();
    LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key)?).seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::empty(),
        &mut record,
    )?;

    let own_length = u8::try_from(ours.len()).map_err(|_| Unspecified)?;
    Ok([
        salt.as_slice(),
        &RECORD_SIZE.to_be_bytes(),
        &[own_length],
        ours,
        &record,
    ]
    .concat())
}

#[cfg(test)]
mod tests {
    use aws_lc_rs::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey as Verifier};
    use serde_json::Value;

    use super::*;

    fn bytes(text: &str) -> Vec<u8> {
        BASE64.decode(text).unwrap()
    }

    /// The example of RFC 8291, section 5 and appendix A.
    #[test]
    fn a_message_is_encrypted_like_the_example_of_the_standard() {
        let sealed = seal(
            &bytes("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"),
            &bytes("BTBZMqHH6r4Tts7J_aSIgg"),
            &bytes("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            &bytes("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"),
            &bytes("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap(),
            b"When I grow up, I want to be a watermelon",
        )
        .unwrap();
        assert_eq!(
            BASE64.encode(sealed),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn the_token_is_for_the_push_service_and_signed_by_the_gateway() {
        let push = WebPush::new().unwrap();
        let key = push.new_key().unwrap();
        let header = authorization(&key, "https://push.example/send/abc", 1000).unwrap();
        let (token, public) = header
            .strip_prefix("vapid t=")
            .and_then(|rest| rest.split_once(", k="))
            .unwrap();
        assert_eq!(public, push.public_key(&key).unwrap());
        assert_eq!(bytes(public).len(), 65);

        let (content, signature) = token.rsplit_once('.').unwrap();
        Verifier::new(&ECDSA_P256_SHA256_FIXED, bytes(public))
            .verify(content.as_bytes(), &bytes(signature))
            .unwrap();
        let claims: Value =
            serde_json::from_slice(&bytes(content.split_once('.').unwrap().1)).unwrap();
        assert_eq!(claims["aud"], "https://push.example");
        assert_eq!(claims["exp"], 1000 + 12 * 3600);
    }

    #[test]
    fn a_device_without_proper_keys_is_no_reason_to_try_again() {
        let device = PushDevice {
            name: String::new(),
            endpoint: "https://push.example".into(),
            p256dh: "AAAA".into(),
            auth: "AAAA".into(),
            added_at: chrono::Utc::now(),
        };
        assert!(encrypt(&device, b"x").is_err());
    }
}
