use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;

use super::json_ok;
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    q: Option<String>,
}

pub async fn show(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(
        ops::search(&state, viewer.map(|user| user.id), query.q.as_deref().unwrap_or("")).await?,
    ))
}
