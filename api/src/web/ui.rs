use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Redirect, Response};
use include_dir::{Dir, include_dir};
use livisi_postgres::PostgresAssetsRepository;
use path_clean::clean;
use tokio::sync::Semaphore;

use crate::application::{AppState, Mode};

static EMBEDDED_UI_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/static");

pub(crate) async fn root_redirect() -> impl IntoResponse {
    Redirect::temporary("/ui/")
}

pub(crate) async fn ui_redirect() -> impl IntoResponse {
    Redirect::temporary("/ui/")
}

pub(crate) async fn index() -> Response {
    serve_ui_asset("index.html".to_string(), true).await
}

pub(crate) async fn get_ui_file(Path(path): Path<String>) -> Response {
    serve_ui_asset(path, true).await
}

async fn serve_ui_asset(path: String, fallback_to_index: bool) -> Response {
    let requested_path = clean("/".to_owned() + path.trim_start_matches('/'));
    let requested_str = requested_path.to_string_lossy().replace('\\', "/");

    if !requested_str.starts_with('/') {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    }

    let relative_path = requested_str.trim_start_matches('/');
    let has_file_extension = relative_path.contains('.');

    if has_file_extension {
        return serve_embedded_ui_file(relative_path)
            .unwrap_or_else(|| (StatusCode::NOT_FOUND, "Not found").into_response());
    }

    if fallback_to_index {
        return serve_embedded_ui_file("index.html").unwrap_or_else(|| {
            log::warn!(
                "No embedded UI build found. index.html missing in api/static at compile time."
            );
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "Embedded UI missing. Build ui-new and rebuild the Rust binary.",
            )
                .into_response()
        });
    }

    (StatusCode::NOT_FOUND, "Not found").into_response()
}

fn serve_embedded_ui_file(path: &str) -> Option<Response> {
    EMBEDDED_UI_DIR.get_file(path).map(|file| {
        (
            [(header::CONTENT_TYPE, content_type_from_path(path))],
            file.contents().to_vec(),
        )
            .into_response()
    })
}

/// Where the files of the SHC's resource server are kept once they were fetched.
#[async_trait]
pub trait AssetStore: Send + Sync {
    async fn get(&self, path: &str) -> Option<Vec<u8>>;
    async fn put(&self, path: &str, content: &[u8]);
}

#[async_trait]
impl AssetStore for PostgresAssetsRepository {
    async fn get(&self, path: &str) -> Option<Vec<u8>> {
        PostgresAssetsRepository::get(self, path)
            .await
            .unwrap_or_else(|err| {
                log::warn!("{err}");
                None
            })
    }

    async fn put(&self, path: &str, content: &[u8]) {
        if let Err(err) = PostgresAssetsRepository::put(self, path, content).await {
            log::warn!("{err}");
        }
    }
}

pub(crate) async fn get_images(
    State(state): State<AppState>,
    Path(tail): Path<String>,
) -> Response {
    get_cached_remote_asset(state, "images", tail).await
}

pub(crate) async fn get_resources(
    State(state): State<AppState>,
    Path(tail): Path<String>,
) -> Response {
    get_cached_remote_asset(state, "resources", tail).await
}

/// How the files of the SHC's resource server are fetched. Anybody may ask for one, as an `<img>`
/// cannot log in, so the SHC is only asked for a few at a time.
#[derive(Clone)]
pub struct AssetSource {
    client: reqwest::Client,
    permits: Arc<Semaphore>,
}

const ASSETS_AT_ONCE: usize = 4;
const ASSET_PATIENCE: Duration = Duration::from_secs(10);

impl Default for AssetSource {
    fn default() -> Self {
        Self {
            client: reqwest::Client::new(),
            permits: Arc::new(Semaphore::new(ASSETS_AT_ONCE)),
        }
    }
}

impl AssetSource {
    /// The file, or the status to answer with when there is none.
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, StatusCode> {
        let fetched = tokio::time::timeout(ASSET_PATIENCE, async {
            let _permit = self.permits.acquire().await;
            let response = self.client.get(url).send().await?;
            let status = response.status();
            let content_type = response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default();
            if !is_asset(status, content_type) {
                return Ok(Err(status));
            }
            Ok::<_, reqwest::Error>(Ok(response.bytes().await?.to_vec()))
        })
        .await;
        match fetched {
            Ok(Ok(Ok(data))) => Ok(data),
            Ok(Ok(Err(status))) if status.is_success() || status == StatusCode::NOT_FOUND => {
                Err(StatusCode::NOT_FOUND)
            }
            Ok(Ok(Err(status))) => {
                log::warn!("The SHC answered {status} for a remote asset");
                Err(StatusCode::BAD_GATEWAY)
            }
            Ok(Err(err)) => {
                log::error!("Could not fetch remote asset: {}", err);
                Err(StatusCode::BAD_GATEWAY)
            }
            Err(_) => Err(StatusCode::GATEWAY_TIMEOUT),
        }
    }
}

/// Whether an answer of the SHC is the file that was asked for. A page is what a web server hands
/// out when it does not have the file.
fn is_asset(status: StatusCode, content_type: &str) -> bool {
    status.is_success() && !content_type.starts_with("text/html")
}

/// The path of a file on the resource server. What would make many names out of one file, such as
/// a query, is refused: each name is kept as a file of its own.
fn asset_path(prefix: &str, tail: &str) -> Option<String> {
    let path = clean(format!("/{prefix}/{tail}"));
    let path = path.to_string_lossy().replace('\\', "/");
    let is_plain = !path.contains(['?', '#', '%']) && !path.contains(char::is_control);
    (is_plain && path.starts_with(&format!("/{prefix}/"))).then_some(path)
}

async fn get_cached_remote_asset(state: AppState, prefix: &str, tail: String) -> Response {
    let Some(path) = asset_path(prefix, &tail) else {
        return (StatusCode::BAD_REQUEST, "Invalid path").into_response();
    };

    // Assets are bytes (PNG, JPG, fonts), so they must not go through a String. The SHC is no longer
    // developed: a file that was fetched once is kept for good.
    let data = match state.assets.get(&path).await {
        Some(cached) => cached,
        // Without a controller there is nobody else to ask.
        None if state.mode == Mode::Standalone => {
            return (StatusCode::NOT_FOUND, "No such asset").into_response();
        }
        None => {
            let url = format!("{}{}", state.resource_base_url, path);
            match state.asset_source.fetch(&url).await {
                Ok(data) => {
                    state.assets.put(&path, &data).await;
                    data
                }
                Err(status) => return (status, "No such asset").into_response(),
            }
        }
    };
    (
        [(header::CONTENT_TYPE, content_type_from_path(&path))],
        data,
    )
        .into_response()
}

fn content_type_from_path(path: &str) -> &'static str {
    if path.ends_with(".svg") {
        "image/svg+xml"
    } else if path.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if path.ends_with(".js") || path.ends_with(".mjs") {
        "application/javascript; charset=utf-8"
    } else if path.ends_with(".map") {
        "application/json; charset=utf-8"
    } else if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if path.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if path.ends_with(".webmanifest") {
        "application/manifest+json"
    } else if path.ends_with(".png") {
        "image/png"
    } else if path.ends_with(".jpg") || path.ends_with(".jpeg") {
        "image/jpeg"
    } else if path.ends_with(".gif") {
        "image/gif"
    } else if path.ends_with(".webp") {
        "image/webp"
    } else if path.ends_with(".woff") {
        "font/woff"
    } else if path.ends_with(".woff2") {
        "font/woff2"
    } else if path.ends_with(".ttf") {
        "font/ttf"
    } else if path.ends_with(".ico") {
        "image/x-icon"
    } else {
        "application/octet-stream"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_has_one_name() {
        let path = |tail| asset_path("images", tail);
        assert_eq!(path("a/b.svg").as_deref(), Some("/images/a/b.svg"));
        assert_eq!(path("a/./x/../b.svg").as_deref(), Some("/images/a/b.svg"));
        // As it arrives here, already decoded once.
        for tail in ["b.svg?1", "b.svg#1", "%62.svg", "b.svg\n", "../device", "."] {
            assert_eq!(path(tail), None, "{tail:?}");
        }
        assert_eq!(asset_path("images", "../imagesque/b.svg"), None);
    }

    #[test]
    fn neither_an_error_nor_a_page_is_an_asset() {
        assert!(is_asset(StatusCode::OK, "image/png"));
        assert!(is_asset(StatusCode::OK, ""));
        assert!(!is_asset(StatusCode::OK, "text/html; charset=utf-8"));
        assert!(!is_asset(StatusCode::NOT_FOUND, "image/png"));
    }
}
