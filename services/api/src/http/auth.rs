use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;

use serde::Deserialize;

use super::{json_cookie, json_ok};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct MagicBody {
    email: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyBody {
    token: String,
}

pub async fn magic_link(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<MagicBody>,
) -> Result<Response, ApiError> {
    state.limiter.hit(&format!("magic:{}", body.email.trim().to_lowercase()), 5, Duration::from_secs(600))?;
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::send_magic(&state, &user, &body.email).await?))
}

pub async fn verify(
    State(state): State<AppState>,
    Json(body): Json<VerifyBody>,
) -> Result<Response, ApiError> {
    state.limiter.hit("verify", 20, Duration::from_secs(600))?;
    let (profile, cookie) = ops::verify_token(&state, &body.token).await?;
    Ok(json_cookie(profile, cookie))
}

/// Same operation as verify: the token attaches the email or merges accounts.
pub async fn merge(
    State(state): State<AppState>,
    Json(body): Json<VerifyBody>,
) -> Result<Response, ApiError> {
    verify(State(state), Json(body)).await
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct Unused {
    token: String,
}
