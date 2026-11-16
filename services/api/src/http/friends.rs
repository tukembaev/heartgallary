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
pub struct FriendBody {
    nickname: Option<String>,
    invite_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AcceptBody {
    user_id: Uuid,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::list_friends(&state, user.id).await?))
}

pub async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<FriendBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(
        ops::create_friend(&state, user.id, body.nickname.as_deref(), body.invite_code.as_deref()).await?,
    ))
}

pub async fn accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AcceptBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::accept_friend(&state, user.id, body.user_id).await?))
}
