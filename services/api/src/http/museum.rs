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
pub struct EquipBody {
    slot: i32,
    card_id: Option<Uuid>,
}

pub async fn equip(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<EquipBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::equip(&state, user.id, body.slot, body.card_id).await?))
}

pub async fn show(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::museum(&state, viewer.map(|user| user.id), user_id).await?))
}
