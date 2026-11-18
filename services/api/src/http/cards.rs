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
pub struct CraftBody {
    artwork_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct DismantleBody {
    #[serde(default)]
    artwork_id: Option<Uuid>,
    #[serde(default)]
    genre_slug: Option<String>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    qty: Option<u32>,
    #[serde(default)]
    all_extras: bool,
}

#[derive(Debug, Deserialize)]
pub struct MeltPickBody {
    artwork_id: Uuid,
    qty: u32,
}

#[derive(Debug, Deserialize)]
pub struct MeltBody {
    genre_slug: String,
    from: String,
    #[serde(default)]
    selection: Option<Vec<MeltPickBody>>,
}

fn require_key(headers: &HeaderMap) -> Result<String, ApiError> {
    idempotency_key(headers)?.ok_or_else(|| ApiError::bad("idempotency key is required"))
}

pub async fn craft(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CraftBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::craft(&state, user.id, body.artwork_id).await?))
}

pub async fn dismantle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DismantleBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(
        ops::dismantle(
            &state,
            user.id,
            body.artwork_id,
            body.genre_slug.as_deref(),
            body.all,
            body.qty,
            body.all_extras,
            &key,
        )
        .await?,
    ))
}

pub async fn melt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<MeltBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    let picks: Option<Vec<(Uuid, u32)>> = body
        .selection
        .map(|items| items.into_iter().map(|item| (item.artwork_id, item.qty)).collect());
    Ok(json_ok(
        ops::melt(&state, user.id, &body.genre_slug, &body.from, picks.as_deref(), &key).await?,
    ))
}
