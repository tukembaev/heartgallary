use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde_json::Value;

use super::{json_cookie, json_ok, limit_user};
use crate::cookie;
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

pub async fn show(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::show_me(&state, &user).await?))
}

pub async fn update(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::patch_me(&state, &user, &body).await?))
}

pub async fn remove(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    ops::delete_me(&state, &user).await?;
    Ok(json_cookie(serde_json::json!({"deleted": true}), cookie::clear_header()))
}

pub async fn export(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::export_me(&state, &user).await?))
}

pub async fn favorite_artists(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::favorite_artists(&state, user.id).await?))
}
