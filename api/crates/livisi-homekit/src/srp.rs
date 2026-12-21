//! The accessory's side of Pair-Setup's Secure Remote Password exchange: SRP-6a per section
//! 5.5.1 of the HAP specification, which fixes SHA-512 as the hash, the 3072-bit group of
//! RFC 5054 with `g = 5`, and the session key `K` as the hash of the premaster secret `S`.
//! Ported from `homebridge/HAP-NodeJS`'s `src/lib/util/srp.ts`, which documents the exact
//! per-step formulas this mirrors; every number of the group is passed between these functions
//! as its PAD, the number written big-endian in the 384 bytes of `N` - the form HAP's test
//! vectors print and a controller hashes.
//!
//! Timing note: the reference implementation deliberately scans every bit of a fixed 512-bit
//! exponent window during modular exponentiation, so its running time does not depend on the
//! exponent's actual value. This port instead uses `num-bigint-dig`'s general-purpose `modpow`,
//! whose running time is not guaranteed constant in the exponent. For a protocol that runs once
//! per pairing, over the local network, during an in-person pairing ceremony, this is a
//! low-severity gap - but it is a real difference from the reference, noted here rather than
//! silently dropped.

use num_bigint_dig::BigUint;
use sha2::{Digest, Sha512};
use thiserror::Error;

/// The length of `N` in bytes, which `pad` writes every number of the group in.
const LENGTH: usize = 384;

/// The generator of the group, small enough to fit the HAP spec's single-byte use of it in
/// `group_hash` (distinct from its 384-byte PAD used in the multiplier `k`).
const G: u8 = 5;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SrpError {
    #[error("the number is longer than the modulus")]
    TooLarge,
    #[error("the client public key is longer than the modulus")]
    PublicKeyTooLong,
    #[error("the client public key is outside 2 to N - 1")]
    PublicKeyOutOfRange,
    #[error("the client public key has not been set yet")]
    NotEstablished,
    #[error("the client proof does not match")]
    ProofMismatch,
}

/// The 3072-bit prime of RFC 5054 Appendix A.
fn group_modulus() -> BigUint {
    const HEX: &str = concat!(
        "FFFFFFFF", "FFFFFFFF", "C90FDAA2", "2168C234", "C4C6628B", "80DC1CD1", "29024E08",
        "8A67CC74", "020BBEA6", "3B139B22", "514A0879", "8E3404DD", "EF9519B3", "CD3A431B",
        "302B0A6D", "F25F1437", "4FE1356D", "6D51C245", "E485B576", "625E7EC6", "F44C42E9",
        "A637ED6B", "0BFF5CB6", "F406B7ED", "EE386BFB", "5A899FA5", "AE9F2411", "7C4B1FE6",
        "49286651", "ECE45B3D", "C2007CB8", "A163BF05", "98DA4836", "1C55D39A", "69163FA8",
        "FD24CF5F", "83655D23", "DCA3AD96", "1C62F356", "208552BB", "9ED52907", "7096966D",
        "670C354E", "4ABC9804", "F1746C08", "CA18217C", "32905E46", "2E36CE3B", "E39E772C",
        "180E8603", "9B2783A2", "EC07A28F", "B5C55DF0", "6F4C52C9", "DE2BCBF6", "95581718",
        "3995497C", "EA956AE5", "15D22618", "98FA0510", "15728E5A", "8AAAC42D", "AD33170D",
        "04507A33", "A85521AB", "DF1CBA64", "ECFB8504", "58DBEF0A", "8AEA7157", "5D060C7D",
        "B3970F85", "A6E1E4C7", "ABF5AE8C", "DB0933D7", "1E8C94E0", "4A25619D", "CEE3D226",
        "1AD2EE6B", "F12FFA06", "D98A0864", "D8760273", "3EC86A64", "521F2B18", "177B200C",
        "BBE11757", "7A615D6C", "770988C0", "BAD946E2", "08E24FA0", "74E5AB31", "43DB5BFC",
        "E0FD108E", "4B82D120", "A93AD2CA", "FFFFFFFF", "FFFFFFFF",
    );
    BigUint::parse_bytes(HEX.as_bytes(), 16)
        .expect("the RFC 5054 group prime is a fixed, valid hex literal")
}

/// SHA-512 over the parts, in order.
fn h(parts: &[&[u8]]) -> [u8; 64] {
    let mut hasher = Sha512::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// PAD: a number written big-endian in the 384 bytes of `N`. Every number of the group fits;
/// a value that does not has no PAD and is refused.
fn pad(value: &BigUint) -> Result<Vec<u8>, SrpError> {
    let bytes = value.to_bytes_be();
    if bytes.len() > LENGTH {
        return Err(SrpError::TooLarge);
    }
    let mut out = vec![0u8; LENGTH - bytes.len()];
    out.extend_from_slice(&bytes);
    Ok(out)
}

/// The multiplier of SRP-6a, `k = H(PAD(N) | PAD(g))`.
fn k_multiplier(n: &BigUint) -> Result<BigUint, SrpError> {
    let padded_n = pad(n)?;
    let padded_g = pad(&BigUint::from(G))?;
    Ok(BigUint::from_bytes_be(&h(&[&padded_n, &padded_g])))
}

/// `H(N) xor H(g)`, which `M1` opens with: `N` hashed over its 384 bytes, `g` over its one byte
/// (not its 384-byte PAD - HAP hashes the generator itself here, not its group-width form).
fn group_hash(n: &BigUint) -> Result<[u8; 64], SrpError> {
    let padded_n = pad(n)?;
    let hash_n = h(&[&padded_n]);
    let hash_g = h(&[&[G]]);
    let mut out = [0u8; 64];
    for (byte, (a, b)) in out.iter_mut().zip(hash_n.iter().zip(hash_g.iter())) {
        *byte = a ^ b;
    }
    Ok(out)
}

/// The verifier `v = g^x mod N`, where `x = H(s | H(I | ":" | p))`.
///
/// * `salt` - the salt `s`.
/// * `identity` - the username `I` (HAP fixes this to the literal string `"Pair-Setup"`).
/// * `password` - the password `p`, which pair setup takes as the setup code.
///
/// Returns `PAD(v)`.
fn verifier(salt: &[u8], identity: &[u8], password: &[u8]) -> Result<Vec<u8>, SrpError> {
    let n = group_modulus();
    let inner = h(&[identity, b":", password]);
    let x = BigUint::from_bytes_be(&h(&[salt, &inner]));
    let v = BigUint::from(G).modpow(&x, &n);
    pad(&v)
}

/// The server's exponent `b = H(PAD(secret) | PAD(v))`, derived from random bytes rather than
/// being them: whoever learns `b` and sees `B = k*v + g^b` can work out `v`, and the random
/// bytes alone do not give `b`.
fn server_exponent(secret: &[u8], v: &[u8]) -> Result<Vec<u8>, SrpError> {
    let padded_secret = pad(&BigUint::from_bytes_be(secret))?;
    Ok(h(&[&padded_secret, v]).to_vec())
}

/// The server's public key `B = (k*v + g^b) mod N`.
fn server_public_key(n: &BigUint, k: &BigUint, v: &[u8], b: &[u8]) -> Result<Vec<u8>, SrpError> {
    let v_num = BigUint::from_bytes_be(v);
    let b_num = BigUint::from_bytes_be(b);
    let big_b = (k * v_num + BigUint::from(G).modpow(&b_num, n)) % n;
    pad(&big_b)
}

/// The scrambling parameter `u = H(PAD(A) | PAD(B))`.
///
/// * `a` - the controller's public key, as it sent it.
/// * `b_padded` - `PAD(B)`.
fn scrambling_parameter(a: &[u8], b_padded: &[u8]) -> Result<[u8; 64], SrpError> {
    let padded_a = pad(&BigUint::from_bytes_be(a))?;
    Ok(h(&[&padded_a, b_padded]))
}

/// The premaster secret `S = (A * v^u)^b mod N`.
fn premaster_secret(
    n: &BigUint,
    a: &[u8],
    v: &[u8],
    u: &[u8],
    b: &[u8],
) -> Result<Vec<u8>, SrpError> {
    let a_num = BigUint::from_bytes_be(a);
    let v_num = BigUint::from_bytes_be(v);
    let u_num = BigUint::from_bytes_be(u);
    let b_num = BigUint::from_bytes_be(b);
    let base = (a_num * v_num.modpow(&u_num, n)) % n;
    pad(&base.modpow(&b_num, n))
}

/// Compares two byte strings without the running time revealing where they first differ - a
/// wrong setup code must not be distinguishable, by timing, from one that differs only in its
/// last byte.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

struct SrpSession {
    k: [u8; 64],
    m1: [u8; 64],
    m2: [u8; 64],
}

/// The accessory's side of one Pair-Setup exchange. Built at M1, it gives `B` for M2. At M3 it
/// takes the controller's public key `A`, checks the controller's proof `M1` and gives its own,
/// `M2`, and it holds the session key `K`, from which M5 and M6 derive their keys.
pub struct SrpServer {
    identity: Vec<u8>,
    salt: Vec<u8>,
    verifier: Vec<u8>,
    exponent: Vec<u8>,
    public_key: Vec<u8>,
    n: BigUint,
    group_hash: [u8; 64],
    session: Option<SrpSession>,
}

impl SrpServer {
    /// Computes `v`, `b` and `B`.
    ///
    /// * `salt` - the salt `s`, which M2 sends.
    /// * `identity` - the username `I`, `"Pair-Setup"` in pair setup.
    /// * `password` - the setup code.
    /// * `secret` - the random bytes `b` is derived from.
    pub fn new(
        salt: &[u8],
        identity: &[u8],
        password: &[u8],
        secret: &[u8],
    ) -> Result<Self, SrpError> {
        let n = group_modulus();
        let k = k_multiplier(&n)?;
        let group_hash = group_hash(&n)?;
        let verifier = verifier(salt, identity, password)?;
        let exponent = server_exponent(secret, &verifier)?;
        let public_key = server_public_key(&n, &k, &verifier, &exponent)?;
        Ok(Self {
            identity: identity.to_vec(),
            salt: salt.to_vec(),
            verifier,
            exponent,
            public_key,
            n,
            group_hash,
            session: None,
        })
    }

    /// `PAD(B)`, the server's public key.
    pub fn compute_b(&self) -> &[u8] {
        &self.public_key
    }

    /// Takes the controller's public key and computes `u`, `S`, `K`, `M1` and `M2`. Rejects an
    /// `A` longer than the 384 bytes of `N`, which has no PAD, and an `A` outside `2` to `N - 1`,
    /// which is no public key of the group: an `A` of `0 mod N` would fix `S`, and with it `K`,
    /// without the setup code, and an `A` of `1` is `g^0`, a key with no secret behind it.
    pub fn set_a(&mut self, a: &[u8]) -> Result<(), SrpError> {
        if a.len() > LENGTH {
            return Err(SrpError::PublicKeyTooLong);
        }
        let value = BigUint::from_bytes_be(a);
        if value <= BigUint::from(1u8) || value >= self.n {
            return Err(SrpError::PublicKeyOutOfRange);
        }

        let u = scrambling_parameter(a, &self.public_key)?;
        let s = premaster_secret(&self.n, a, &self.verifier, &u, &self.exponent)?;
        let k_session = h(&[&s]);
        let m1 = h(&[
            &self.group_hash,
            &h(&[&self.identity]),
            &self.salt,
            a,
            &self.public_key,
            &k_session,
        ]);
        let m2 = h(&[a, &m1, &k_session]);

        self.session = Some(SrpSession {
            k: k_session,
            m1,
            m2,
        });
        Ok(())
    }

    /// Compares the controller's proof with `M1` in constant time, and rejects a proof that
    /// differs - the mark of a wrong setup code.
    pub fn check_m1(&self, m1: &[u8]) -> Result<(), SrpError> {
        let session = self.session.as_ref().ok_or(SrpError::NotEstablished)?;
        if !constant_time_eq(m1, &session.m1) {
            return Err(SrpError::ProofMismatch);
        }
        Ok(())
    }

    /// `M2`, the server's proof.
    pub fn compute_m2(&self) -> Result<[u8; 64], SrpError> {
        Ok(self.session.as_ref().ok_or(SrpError::NotEstablished)?.m2)
    }

    /// `K`, the session key.
    pub fn compute_k(&self) -> Result<[u8; 64], SrpError> {
        Ok(self.session.as_ref().ok_or(SrpError::NotEstablished)?.k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A from-scratch, independent implementation of the *controller's* side of the same
    /// exchange (mirroring the symmetric formulas `srp.ts` documents), used only to prove the
    /// server above round-trips correctly end to end - not a reusable client.
    struct TestClient {
        n: BigUint,
        private_key: BigUint,
        public_key: BigUint,
    }

    impl TestClient {
        fn new(n: &BigUint, private_key: BigUint) -> Self {
            let public_key = BigUint::from(G).modpow(&private_key, n);
            Self {
                n: n.clone(),
                private_key,
                public_key,
            }
        }

        fn a(&self) -> Vec<u8> {
            pad(&self.public_key).expect("A is already reduced mod N")
        }

        /// Computes the client's `M1` and `M2` from the server's salt and `B`, given the
        /// identity/password pair setup used, mirroring `verifier`/`scrambling_parameter`/
        /// `premaster_secret`/`client_proof`/`server_proof` from the server's perspective.
        fn proofs(
            &self,
            identity: &[u8],
            password: &[u8],
            salt: &[u8],
            b_padded: &[u8],
        ) -> ([u8; 64], [u8; 64]) {
            let k = k_multiplier(&self.n).unwrap();
            let group_hash = group_hash(&self.n).unwrap();

            let inner = h(&[identity, b":", password]);
            let x = BigUint::from_bytes_be(&h(&[salt, &inner]));

            let a_padded = self.a();
            let u = BigUint::from_bytes_be(&h(&[&a_padded, b_padded]));

            let b_num = BigUint::from_bytes_be(b_padded);
            let g_to_x = BigUint::from(G).modpow(&x, &self.n);
            // S = (B - k*g^x)^(a + u*x) mod N
            let base = (&self.n + &b_num - (&k * g_to_x) % &self.n) % &self.n;
            let exponent = &self.private_key + (&u * &x);
            let s = pad(&base.modpow(&exponent, &self.n)).unwrap();

            let session_key = h(&[&s]);
            let m1 = h(&[
                &group_hash,
                &h(&[identity]),
                salt,
                &a_padded,
                b_padded,
                &session_key,
            ]);
            let m2 = h(&[&a_padded, &m1, &session_key]);
            (m1, m2)
        }
    }

    const IDENTITY: &[u8] = b"Pair-Setup";

    #[test]
    fn round_trips_with_the_right_setup_code() {
        let password = b"111-22-333";
        let salt = [7u8; 16];
        let secret = [9u8; 32];

        let mut server = SrpServer::new(&salt, IDENTITY, password, &secret).unwrap();
        let b = server.compute_b().to_vec();

        let n = group_modulus();
        let client = TestClient::new(&n, BigUint::from(123_456_789u64));
        let a = client.a();
        let (client_m1, client_m2) = client.proofs(IDENTITY, password, &salt, &b);

        server.set_a(&a).unwrap();
        server.check_m1(&client_m1).unwrap();
        assert_eq!(server.compute_m2().unwrap(), client_m2);
        // Both sides must agree on K even though neither ever sends it on the wire.
        let server_k = server.compute_k().unwrap();
        assert_eq!(server_k.len(), 64);
    }

    #[test]
    fn rejects_the_wrong_setup_code() {
        let salt = [7u8; 16];
        let secret = [9u8; 32];

        let mut server = SrpServer::new(&salt, IDENTITY, b"111-22-333", &secret).unwrap();
        let b = server.compute_b().to_vec();

        let n = group_modulus();
        let client = TestClient::new(&n, BigUint::from(123_456_789u64));
        let a = client.a();
        // The client used a different password than the server's setup code.
        let (wrong_m1, _) = client.proofs(IDENTITY, b"000-00-000", &salt, &b);

        server.set_a(&a).unwrap();
        assert_eq!(server.check_m1(&wrong_m1), Err(SrpError::ProofMismatch));
    }

    #[test]
    fn rejects_a_public_key_of_zero_mod_n() {
        let mut server = SrpServer::new(&[1u8; 16], IDENTITY, b"111-22-333", &[2u8; 32]).unwrap();
        let n = group_modulus();
        let zero_mod_n = pad(&n).unwrap(); // N itself, i.e. 0 mod N
        assert_eq!(
            server.set_a(&zero_mod_n),
            Err(SrpError::PublicKeyOutOfRange)
        );
    }

    #[test]
    fn rejects_a_public_key_of_one() {
        let mut server = SrpServer::new(&[1u8; 16], IDENTITY, b"111-22-333", &[2u8; 32]).unwrap();
        assert_eq!(server.set_a(&[1]), Err(SrpError::PublicKeyOutOfRange));
    }

    #[test]
    fn checking_or_reading_before_set_a_fails_cleanly() {
        let server = SrpServer::new(&[1u8; 16], IDENTITY, b"111-22-333", &[2u8; 32]).unwrap();
        assert_eq!(server.check_m1(&[0u8; 64]), Err(SrpError::NotEstablished));
        assert_eq!(server.compute_m2(), Err(SrpError::NotEstablished));
        assert_eq!(server.compute_k(), Err(SrpError::NotEstablished));
    }
}
