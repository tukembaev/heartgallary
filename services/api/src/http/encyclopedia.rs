use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use uuid::Uuid;

use super::{json_ok, limit_user};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct BeaconBody {
    x: f64,
    y: f64,
    text: String,
}

pub async fn artwork(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::artwork(&state, viewer.map(|user| user.id), id).await?))
}

pub async fn artist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::artist(&state, viewer.map(|user| user.id), id).await?))
}

pub async fn create_beacon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<BeaconBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::create_beacon(&state, id, body.x, body.y, &body.text).await?))
}

pub async fn delete_beacon(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, beacon_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::delete_beacon(&state, id, beacon_id).await?))
}

pub async fn genre(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::genre(&state, viewer.map(|user| user.id), &id).await?))
}
