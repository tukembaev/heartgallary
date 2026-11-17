use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;

use super::json_ok;
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::collection(&state, user.id).await?))
}

pub async fn catalog(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::catalog(&state, user.id).await?))
}

pub async fn feed(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::explore_feed(&state, user.id).await?))
}

pub async fn by_genre(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(genre): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::by_genre(&state, user.id, &genre).await?))
}
