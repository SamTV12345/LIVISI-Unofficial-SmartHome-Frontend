//! Transport layer for the HomeKit Accessory Protocol (HAP).
//!
//! A HAP accessory is reached over a plain TCP connection that starts out as ordinary
//! HTTP/1.1, carrying only the pairing endpoints (`POST /pair-setup`, `POST /pair-verify`),
//! whose request and response bodies are raw TLV8 ([`crate::tlv`]), not JSON. Once Pair-Verify
//! succeeds, every later byte on that *same* connection, in both directions, is wrapped in
//! HAP's own record-layer framing (not TLS) before being HTTP/1.1 again underneath. This module
//! provides:
//!
//! - [`EncryptedStream`]: an `AsyncRead`/`AsyncWrite` wrapper that applies that framing
//!   transparently, so the rest of the HTTP stack can treat a verified connection exactly like
//!   a plain socket.
//! - [`router`]: the plaintext HTTP route skeleton (paths, methods, `Content-Type`s) that the
//!   pairing and data-model work will fill in.
//!
//! Frame format (cross-checked against `layerEncrypt`/`layerDecrypt` in HAP-NodeJS's
//! `src/lib/util/hapCrypto.ts`): each frame is `length: u16-LE || ciphertext || tag: [u8; 16]`,
//! where `ciphertext`/`tag` are ChaCha20-Poly1305 over at most `0x400` (1024) plaintext bytes,
//! with the 2-byte length as the AAD, and the nonce is an 8-byte little-endian frame counter
//! (independent per direction) left-padded to the cipher's 12-byte nonce size.

use std::collections::HashMap;
use std::pin::Pin;
use std::task::{Context, Poll};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Maximum plaintext bytes per record-layer frame, fixed by the HAP specification.
const MAX_FRAME_PLAINTEXT: usize = 0x400;
/// ChaCha20-Poly1305 authentication tag length.
const TAG_LEN: usize = 16;
/// Length prefix on each frame.
const LENGTH_PREFIX_LEN: usize = 2;

/// The two session keys a completed Pair-Verify handshake produces, one per direction.
///
/// This module only consumes these keys to frame and (de)encrypt traffic; deriving them
/// (HKDF over the shared secret) is the Pair-Verify module's job.
pub struct SessionKeys {
    pub accessory_to_controller_key: [u8; 32],
    pub controller_to_accessory_key: [u8; 32],
}

/// Wraps an already-connected, already-pair-verified stream so that reads and writes pass
/// through HAP's record-layer framing.
///
/// Implements [`AsyncRead`] and [`AsyncWrite`], so once Pair-Verify has completed on the
/// plaintext socket, this wrapper can be handed to anything that only needs a byte stream
/// (in particular, axum's HTTP serving machinery, see [`router`]'s doc comment).
pub struct EncryptedStream<S> {
    inner: S,
    accessory_to_controller: ChaCha20Poly1305,
    controller_to_accessory: ChaCha20Poly1305,
    read_counter: u64,
    write_counter: u64,
    /// Decrypted plaintext that [`AsyncRead::poll_read`] has not yet handed to its caller.
    decrypted: Vec<u8>,
    /// Bytes read from `inner` that do not yet form a complete frame.
    pending: Vec<u8>,
    /// Bytes from `poll_write` not yet handed to `inner`, already framed.
    write_buf: Vec<u8>,
    write_pos: usize,
}

/// Frame-level errors: either the underlying I/O failed, or a frame did not decrypt and
/// authenticate correctly, which must always be a hard error and never silently dropped.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("record-layer frame failed to decrypt or authenticate")]
    DecryptionFailed,
}

impl<S> EncryptedStream<S> {
    /// Wraps `inner` with the given per-direction session keys. Both frame counters start at 0,
    /// as the spec requires.
    pub fn new(inner: S, keys: SessionKeys) -> Self {
        Self {
            inner,
            accessory_to_controller: ChaCha20Poly1305::new(Key::from_slice(
                &keys.accessory_to_controller_key,
            )),
            controller_to_accessory: ChaCha20Poly1305::new(Key::from_slice(
                &keys.controller_to_accessory_key,
            )),
            read_counter: 0,
            write_counter: 0,
            decrypted: Vec::new(),
            pending: Vec::new(),
            write_buf: Vec::new(),
            write_pos: 0,
        }
    }

    /// Builds the 12-byte AEAD nonce from an 8-byte little-endian frame counter, left-padded
    /// with four zero bytes (HAP's nonces are 8 bytes; `ChaCha20Poly1305` needs 12).
    fn nonce_for(counter: u64) -> Nonce {
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(&counter.to_le_bytes());
        *Nonce::from_slice(&nonce)
    }

    /// Encrypts `plaintext` (of any length) into the wire representation: as many
    /// `length || ciphertext || tag` frames as needed, each carrying at most
    /// [`MAX_FRAME_PLAINTEXT`] plaintext bytes.
    fn encrypt(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            plaintext.len()
                + plaintext.len().div_ceil(MAX_FRAME_PLAINTEXT) * (LENGTH_PREFIX_LEN + TAG_LEN),
        );
        for chunk in plaintext.chunks(MAX_FRAME_PLAINTEXT) {
            let len_bytes = (chunk.len() as u16).to_le_bytes();
            let nonce = Self::nonce_for(self.write_counter);
            self.write_counter += 1;
            // `expect`: encryption with a validated key/nonce pair never fails in this cipher.
            let sealed = self
                .accessory_to_controller
                .encrypt(
                    &nonce,
                    Payload {
                        msg: chunk,
                        aad: &len_bytes,
                    },
                )
                .expect("ChaCha20-Poly1305 encryption with a valid key cannot fail");
            out.extend_from_slice(&len_bytes);
            out.extend_from_slice(&sealed);
        }
        out
    }

    /// Consumes as many complete frames as `self.pending` holds, appending their decrypted
    /// plaintext to `self.decrypted`. Mirrors `layerDecrypt`'s `incompleteFrame` handling:
    /// any leftover bytes that do not yet form a full frame are kept in `self.pending` for the
    /// next call. A frame that fails to decrypt/authenticate is a hard error.
    fn drain_pending(&mut self) -> Result<(), FrameError> {
        let mut offset = 0usize;
        let total = self.pending.len();

        loop {
            if total - offset < LENGTH_PREFIX_LEN {
                break;
            }
            let len_bytes = [self.pending[offset], self.pending[offset + 1]];
            let frame_len = u16::from_le_bytes(len_bytes) as usize;
            let available = total.saturating_sub(offset + LENGTH_PREFIX_LEN + TAG_LEN);
            if frame_len > available {
                break;
            }

            let ciphertext_start = offset + LENGTH_PREFIX_LEN;
            let ciphertext_end = ciphertext_start + frame_len + TAG_LEN;
            let nonce = Self::nonce_for(self.read_counter);
            self.read_counter += 1;
            let plaintext = self
                .controller_to_accessory
                .decrypt(
                    &nonce,
                    Payload {
                        msg: &self.pending[ciphertext_start..ciphertext_end],
                        aad: &len_bytes,
                    },
                )
                .map_err(|_| FrameError::DecryptionFailed)?;
            self.decrypted.extend_from_slice(&plaintext);
            offset = ciphertext_end;
        }

        self.pending.drain(0..offset);
        Ok(())
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for EncryptedStream<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        loop {
            if !self.decrypted.is_empty() {
                let n = std::cmp::min(buf.remaining(), self.decrypted.len());
                buf.put_slice(&self.decrypted[..n]);
                self.decrypted.drain(0..n);
                return Poll::Ready(Ok(()));
            }

            // Read more raw bytes from the underlying socket into a scratch buffer.
            let mut raw = [0u8; 4096];
            let mut raw_buf = ReadBuf::new(&mut raw);
            match Pin::new(&mut self.inner).poll_read(cx, &mut raw_buf) {
                Poll::Ready(Ok(())) => {
                    let filled = raw_buf.filled().len();
                    if filled == 0 {
                        // EOF: if bytes are still pending, they can never be completed.
                        if self.pending.is_empty() {
                            return Poll::Ready(Ok(()));
                        }
                        return Poll::Ready(Err(std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "connection closed with an incomplete HAP record-layer frame",
                        )));
                    }
                    self.pending.extend_from_slice(raw_buf.filled());
                    if let Err(err) = self.drain_pending() {
                        return Poll::Ready(Err(std::io::Error::new(
                            std::io::ErrorKind::InvalidData,
                            err,
                        )));
                    }
                    // Loop again: either we now have decrypted bytes to return, or we need
                    // more raw bytes for a still-incomplete frame.
                }
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for EncryptedStream<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.write_pos >= self.write_buf.len() {
            let framed = self.encrypt(buf);
            self.write_buf = framed;
            self.write_pos = 0;
        }
        match self.as_mut().poll_flush(cx) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(buf.len())),
            Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
            Poll::Pending => Poll::Pending,
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        while self.write_pos < self.write_buf.len() {
            let this = &mut *self;
            match Pin::new(&mut this.inner).poll_write(cx, &this.write_buf[this.write_pos..]) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "failed to write whole HAP record-layer frame",
                    )));
                }
                Poll::Ready(Ok(n)) => self.write_pos += n,
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                Poll::Pending => return Poll::Pending,
            }
        }
        self.write_buf.clear();
        self.write_pos = 0;
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

/// Placeholder response for the handlers below: the real logic lands with the crypto and
/// data-model work this step does not cover.
async fn not_implemented() -> StatusCode {
    StatusCode::NOT_IMPLEMENTED
}

/// The plaintext HTTP/1.1 route skeleton for a HAP accessory server.
///
/// Every route here exists on the controller's TCP connection both before pairing (only
/// `/pair-setup` and `/pair-verify` are meaningful then) and after Pair-Verify, once the
/// connection has been wrapped in an [`EncryptedStream`] - from axum's point of view the router
/// itself does not change, only the transport underneath it.
///
/// Content types, by HAP's requirement:
/// - `/pair-setup`, `/pair-verify`, `/pairings`: `application/pairing+tlv8`, body is raw TLV8
///   ([`crate::tlv`]), not JSON.
/// - `/accessories`, `/characteristics`: `application/hap+json`, body is the JSON data model
///   (`Accessory`/`Service`/`Characteristic`/`AccessoriesResponse`, defined elsewhere).
/// - `/identify`: no body.
///
/// TODO(next step): wiring this router to serve real connections needs, per accepted
/// connection: (1) `tokio::net::TcpListener::accept` to get a plain `TcpStream`; (2) running
/// the Pair-Verify handshake directly on that plaintext stream (handled by the pairing module);
/// (3) on success, wrapping the stream in `EncryptedStream` with the resulting `SessionKeys`;
/// (4) feeding the wrapped stream to axum's lower-level single-connection serving (for example
/// `hyper_util::server::conn::auto::Builder::serve_connection` with this `Router` turned into a
/// `tower::Service` via `Router::into_make_service`/`ServiceExt`, or axum's `serve`-on-one-IO
/// APIs). A full accept loop juggling many concurrent connections, each possibly pre- or
/// post-Pair-Verify, is a separate piece of work and out of scope here.
pub fn router() -> Router {
    Router::new()
        .route("/pair-setup", post(not_implemented))
        .route("/pair-verify", post(not_implemented))
        .route("/pairings", post(not_implemented))
        .route("/identify", post(not_implemented))
        .route("/accessories", get(not_implemented))
        .route(
            "/characteristics",
            get(not_implemented).put(not_implemented),
        )
}

/// Returns the `Content-Type` HAP requires for a given path, for use by whoever fills in the
/// real handlers (axum does not enforce request/response content types on its own).
pub fn content_type_for(path: &str) -> &'static str {
    match path {
        "/pair-setup" | "/pair-verify" | "/pairings" => "application/pairing+tlv8",
        "/accessories" | "/characteristics" => "application/hap+json",
        _ => "application/octet-stream",
    }
}

// Kept only to document the expected shape for callers building a router elsewhere; `put` is
// re-exported through the `router()` builder above via axum's method chaining.
#[allow(dead_code)]
fn _method_reference_for_docs() -> axum::routing::MethodRouter {
    put(not_implemented)
}

#[allow(dead_code)]
fn _txt_record_shape_reference() -> HashMap<String, String> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;

    use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

    use super::*;

    /// A minimal in-memory duplex byte stream, built on `tokio::sync::mpsc` (the crate's `sync`
    /// feature is already a dependency; the convenience `tokio::io::duplex` and
    /// `AsyncReadExt`/`AsyncWriteExt` helpers need the `io-util` feature, which this crate does
    /// not enable, so this and the small poll-driven helpers below stand in for them in tests
    /// only).
    struct ChannelStream {
        tx: UnboundedSender<Vec<u8>>,
        rx: UnboundedReceiver<Vec<u8>>,
        read_buf: Vec<u8>,
    }

    fn channel_pair() -> (ChannelStream, ChannelStream) {
        let (a_tx, b_rx) = unbounded_channel();
        let (b_tx, a_rx) = unbounded_channel();
        (
            ChannelStream {
                tx: a_tx,
                rx: a_rx,
                read_buf: Vec::new(),
            },
            ChannelStream {
                tx: b_tx,
                rx: b_rx,
                read_buf: Vec::new(),
            },
        )
    }

    impl AsyncRead for ChannelStream {
        fn poll_read(
            mut self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            if self.read_buf.is_empty() {
                match self.rx.poll_recv(cx) {
                    Poll::Ready(Some(chunk)) => self.read_buf = chunk,
                    Poll::Ready(None) => return Poll::Ready(Ok(())), // EOF
                    Poll::Pending => return Poll::Pending,
                }
            }
            let n = std::cmp::min(buf.remaining(), self.read_buf.len());
            buf.put_slice(&self.read_buf[..n]);
            self.read_buf.drain(0..n);
            Poll::Ready(Ok(()))
        }
    }

    impl AsyncWrite for ChannelStream {
        fn poll_write(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<std::io::Result<usize>> {
            Poll::Ready(
                self.tx
                    .send(buf.to_vec())
                    .map(|()| buf.len())
                    .map_err(|_| std::io::Error::other("receiver dropped")),
            )
        }

        fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(
            self: Pin<&mut Self>,
            _cx: &mut Context<'_>,
        ) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    async fn write_all<S: AsyncWrite + Unpin>(stream: &mut S, data: &[u8]) {
        let mut remaining = data;
        poll_fn(|cx| {
            while !remaining.is_empty() {
                match Pin::new(&mut *stream).poll_write(cx, remaining) {
                    Poll::Ready(Ok(0)) => panic!("write_all: stream returned 0"),
                    Poll::Ready(Ok(n)) => remaining = &remaining[n..],
                    Poll::Ready(Err(err)) => panic!("write_all failed: {err}"),
                    Poll::Pending => return Poll::Pending,
                }
            }
            Poll::Ready(())
        })
        .await;
    }

    async fn read_some<S: AsyncRead + Unpin>(
        stream: &mut S,
        buf: &mut [u8],
    ) -> std::io::Result<usize> {
        poll_fn(|cx| {
            let mut read_buf = ReadBuf::new(buf);
            match Pin::new(&mut *stream).poll_read(cx, &mut read_buf) {
                Poll::Ready(Ok(())) => Poll::Ready(Ok(read_buf.filled().len())),
                Poll::Ready(Err(err)) => Poll::Ready(Err(err)),
                Poll::Pending => Poll::Pending,
            }
        })
        .await
    }

    async fn read_exact<S: AsyncRead + Unpin>(stream: &mut S, buf: &mut [u8]) {
        let mut filled = 0;
        while filled < buf.len() {
            let n = read_some(stream, &mut buf[filled..])
                .await
                .expect("read_exact failed");
            assert!(n > 0, "read_exact: stream ended early");
            filled += n;
        }
    }

    fn keys(accessory_to_controller: u8, controller_to_accessory: u8) -> SessionKeys {
        SessionKeys {
            accessory_to_controller_key: [accessory_to_controller; 32],
            controller_to_accessory_key: [controller_to_accessory; 32],
        }
    }

    #[tokio::test]
    async fn round_trips_a_multi_frame_payload() {
        let (client_io, server_io) = channel_pair();

        // From the "accessory" (server) side: accessory_to_controller is what it writes with,
        // controller_to_accessory is what it reads with.
        let mut server = EncryptedStream::new(server_io, keys(1, 2));
        // From the "controller" (client) side: the keys are swapped, since each side encrypts
        // with the key the *other* side decrypts with.
        let mut client = EncryptedStream::new(client_io, keys(2, 1));

        let payload = vec![0x42u8; 2500]; // spans 3 frames (1024 + 1024 + 452)

        let write_payload = payload.clone();
        let writer = tokio::spawn(async move {
            write_all(&mut server, &write_payload).await;
        });

        let mut received = vec![0u8; payload.len()];
        read_exact(&mut client, &mut received).await;
        writer.await.unwrap();

        assert_eq!(received, payload);
    }

    #[tokio::test]
    async fn reassembles_frames_delivered_in_small_arbitrary_chunks() {
        let (client_io, server_io) = channel_pair();

        let server = EncryptedStream::new(server_io, keys(5, 6));
        let mut client = EncryptedStream::new(client_io, keys(6, 5));

        let payload: Vec<u8> = (0..2500u32).map(|i| (i % 251) as u8).collect();
        let mut server = server;
        let framed = server.encrypt(&payload);
        let mut server_io = server.into_inner_for_test();

        // Feed the wire bytes to the client's underlying transport in small, uneven chunks to
        // simulate a TCP stream that does not respect frame boundaries.
        let chunk_sizes = [1, 3, 7, 50, 1, 500, 17, 2];
        let raw_writer = tokio::spawn(async move {
            let mut offset = 0usize;
            let mut sizes = chunk_sizes.iter().cycle();
            while offset < framed.len() {
                let size = (*sizes.next().unwrap()).min(framed.len() - offset);
                write_all(&mut server_io, &framed[offset..offset + size]).await;
                offset += size;
            }
        });

        let mut received = vec![0u8; payload.len()];
        read_exact(&mut client, &mut received).await;
        raw_writer.await.unwrap();

        assert_eq!(received, payload);
    }

    #[tokio::test]
    async fn a_tampered_frame_is_a_hard_error_not_a_silent_drop() {
        let (client_io, server_io) = channel_pair();

        let server = EncryptedStream::new(server_io, keys(7, 8));
        let mut client = EncryptedStream::new(client_io, keys(8, 7));

        let mut server = server;
        let mut framed = server.encrypt(b"hello hap");
        // Flip a bit inside the ciphertext, after the 2-byte length prefix.
        framed[3] ^= 0xFF;

        let mut server_io = server.into_inner_for_test();
        let writer = tokio::spawn(async move {
            write_all(&mut server_io, &framed).await;
        });

        let mut buf = [0u8; 16];
        let result = read_some(&mut client, &mut buf).await;
        writer.await.unwrap();

        assert!(result.is_err());
    }

    impl<S> EncryptedStream<S> {
        /// Test-only escape hatch to drive the raw transport directly, bypassing framing, so
        /// tests can inject bytes in arbitrary chunk sizes.
        fn into_inner_for_test(self) -> S {
            self.inner
        }
    }

    #[test]
    fn content_types_match_the_hap_spec() {
        assert_eq!(content_type_for("/pair-setup"), "application/pairing+tlv8");
        assert_eq!(content_type_for("/accessories"), "application/hap+json");
    }
}
