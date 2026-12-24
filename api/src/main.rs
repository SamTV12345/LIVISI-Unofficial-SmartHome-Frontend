//! The public gateway binary: starts the gateway without an SHC inclusion codec
//! or device protocol. See `api::run`, `api::shc_crypto` and `api::shc_protocol`
//! for how a non-public build injects them.

#[tokio::main]
async fn main() -> std::io::Result<()> {
    api::run(None, None).await
}
