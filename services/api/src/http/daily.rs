use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;

use super::{json_ok, limit_user, JsonOrEmpty};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
pub struct ClaimBody {
    genre_slug: Option<String>,
}

pub async fn show(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    let home = ops::home(&state, user.id).await?;
    Ok(json_ok(serde_json::json!({"daily_challenge": home.get("daily_challenge").cloned()})))
}

pub async fn claim(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonOrEmpty(body): JsonOrEmpty<ClaimBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::claim_daily(&state, user.id, body.genre_slug.as_deref()).await?))
}
