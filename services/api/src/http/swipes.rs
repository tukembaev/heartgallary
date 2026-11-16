use axum::extract::State;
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
pub struct SwipeBody {
    artwork_id: Uuid,
    direction: String,
    replace_id: Option<Uuid>,
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SwipeBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::swipe(&state, user.id, body.artwork_id, &body.direction, body.replace_id).await?))
}

pub async fn undo(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::undo_swipe(&state, user.id).await?))
}
