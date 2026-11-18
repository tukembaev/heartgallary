use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;

use super::{idempotency_key, json_ok, limit_user};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OpenBody {
    method: String,
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::list_styles(&state, user.id).await?))
}

pub async fn open(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(body): Json<OpenBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = idempotency_key(&headers)?.ok_or_else(|| ApiError::bad("idempotency key is required"))?;
    Ok(json_ok(ops::open_style(&state, user.id, &slug, &body.method, &key).await?))
}
