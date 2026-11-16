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
pub struct CraftBody {
    artwork_id: Uuid,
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
