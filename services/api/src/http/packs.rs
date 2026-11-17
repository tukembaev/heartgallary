use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use serde::Deserialize;
use uuid::Uuid;

use super::{idempotency_key, json_ok, limit_user};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct OpenBody {
    #[serde(default)]
    genre_slug: Option<String>,
    #[serde(default)]
    artist_id: Option<Uuid>,
    #[serde(default)]
    pay_with: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct BuyBody {
    artwork_id: Uuid,
}

pub async fn open(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<OpenBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let pay_shards = match body.pay_with.as_deref() {
        None | Some("coins") => false,
        Some("shards") => true,
        Some(_) => return Err(ApiError::bad("pay_with must be coins or shards")),
    };
    let key = idempotency_key(&headers)?;
    Ok(json_ok(
        ops::open_pack(&state, user.id, body.genre_slug.as_deref(), body.artist_id, pay_shards, key).await?,
    ))
}

pub async fn odds(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::odds(&state, user.id).await?))
}

pub async fn offers(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::offers(&state, user.id).await?))
}

pub async fn buy(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BuyBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = idempotency_key(&headers)?;
    Ok(json_ok(ops::buy_offer(&state, user.id, body.artwork_id, key).await?))
}
