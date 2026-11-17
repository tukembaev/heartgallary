use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;

use super::{idempotency_key, json_ok, limit_user, JsonOrEmpty};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
pub struct ProgressBody {
    #[serde(default)]
    day_index: i32,
    #[serde(default)]
    answers: Vec<String>,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::trails(&state, user.id).await?))
}

pub async fn show(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::trail(&state, user.id, &slug).await?))
}

pub async fn progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    JsonOrEmpty(body): JsonOrEmpty<ProgressBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = idempotency_key(&headers)?.ok_or_else(|| ApiError::bad("idempotency key is required"))?;
    if body.day_index < 0 {
        return Err(ApiError::bad("day_index"));
    }
    Ok(json_ok(
        ops::trail_progress(&state, user.id, &slug, body.day_index, &body.answers, &key).await?,
    ))
}
