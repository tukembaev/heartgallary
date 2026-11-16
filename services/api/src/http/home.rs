use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;

use super::json_ok;
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

pub async fn show(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::home(&state, user.id).await?))
}
