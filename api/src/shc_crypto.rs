//! The seam for taking a device into the network as an SHC.
//!
//! The gateway defines only this interface. The implementation — reconstructed from the
//! original hub and kept as a trade secret — lives outside this repository and is handed in
//! at startup (see [`crate::run`]). Without it the gateway builds and runs normally; it just
//! cannot act as an SHC, so inclusion is unavailable.

/// Wraps and unwraps the network key that is exchanged when a CoSip/BidCos device is taken
/// into the network. Every value is a fixed-size byte array; the shape is generic, the actual
/// scheme is supplied by the implementation.
pub trait NetworkKeyCodec: Send + Sync {
    /// Wrap the network key for one device. Returns the wrapped key and a 4-byte tag.
    fn wrap(
        &self,
        network_key: &[u8; 16],
        one_time_key: &[u8; 16],
        device_key: &[u8; 16],
        sgtin: &[u8; 12],
        security_sequence: &[u8; 4],
    ) -> ([u8; 16], [u8; 4]);

    /// Recover the network key from a wrapped value.
    fn unwrap(
        &self,
        wrapped: &[u8; 16],
        one_time_key: &[u8; 16],
        device_key: &[u8; 16],
        sgtin: &[u8; 12],
        security_sequence: &[u8; 4],
    ) -> [u8; 16];

    /// Whether a device key matches a wrapped value's tag (needs no one-time key).
    fn device_key_fits(
        &self,
        wrapped: &[u8; 16],
        tag: &[u8; 4],
        device_key: &[u8; 16],
        sgtin: &[u8; 12],
        security_sequence: &[u8; 4],
    ) -> bool;
}
