//! The public gateway binary: starts the gateway without an SHC inclusion codec.
//! See `api::run` and `api::shc_crypto` for how a non-public build injects one.

#[tokio::main]
async fn main() -> std::io::Result<()> {
    api::run(None).await
}
