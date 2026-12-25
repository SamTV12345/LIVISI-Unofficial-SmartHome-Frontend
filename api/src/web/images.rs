//! The pictures of the cameras, which the controller keeps.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use crate::application::AppState;
use crate::web::handlers::upstream_error;

const PAGE_SIZE: u32 = 12;

#[derive(Deserialize)]
pub(crate) struct Which {
    camera: String,
    page: Option<u32>,
}

/// An id becomes part of an address on the controller, so it must not lead anywhere else.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn no_id() -> Response {
    (StatusCode::BAD_REQUEST, "This is no id.").into_response()
}

pub(crate) async fn get_images_of_camera(
    State(state): State<AppState>,
    Query(which): Query<Which>,
) -> Response {
    if !is_id(&which.camera) {
        return no_id();
    }
    let page = which.page.unwrap_or(1).max(1);
    match state.home.images(&which.camera, page, PAGE_SIZE).await {
        Ok(images) => Json(images).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn get_image(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    if !is_id(&id) {
        return no_id();
    }
    match state.home.image(&id).await {
        Ok(image) => Json(image).into_response(),
        Err(err) => upstream_error(err),
    }
}

pub(crate) async fn delete_image(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    if !is_id(&id) {
        return no_id();
    }
    match state.home.delete_image(&id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => upstream_error(err),
    }
}
