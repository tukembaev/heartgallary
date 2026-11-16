use axum::extract::{Query, State};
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

pub async fn show(State(state): State<AppState>, Query(query): Query<SearchQuery>) -> Result<Response, ApiError> {
    Ok(json_ok(ops::search(&state, query.q.as_deref().unwrap_or("")).await?))
}
