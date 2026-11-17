use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;
use uuid::Uuid;

use super::{idempotency_key, json_ok, limit_user, JsonOrEmpty};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
pub struct AnswersBody {
    #[serde(default)]
    answers: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct AttemptAnswer {
    id: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    stage: Option<u32>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AttemptBody {
    #[serde(default)]
    answers: Vec<AttemptAnswer>,
}

#[derive(Debug, Deserialize)]
pub struct RewardPath {
    slug: String,
    tier: String,
}

fn require_key(headers: &HeaderMap) -> Result<String, ApiError> {
    idempotency_key(headers)?.ok_or_else(|| ApiError::bad("idempotency key is required"))
}

fn parse_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::bad("id"))
}

pub async fn list(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::list_paths(&state, user.id).await?))
}

pub async fn show(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::path_detail(&state, user.id, &slug).await?))
}

pub async fn preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::preview_node(&state, user.id, parse_id(&id)?).await?))
}

pub async fn node(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::node_detail(&state, user.id, parse_id(&id)?).await?))
}

pub async fn complete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(ops::complete_node(&state, user.id, parse_id(&id)?, &key).await?))
}

pub async fn start_attempt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(ops::start_attempt(&state, user.id, parse_id(&id)?, &key).await?))
}

pub async fn submit_attempt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    JsonOrEmpty(body): JsonOrEmpty<AttemptBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    let answers: Vec<(String, String, Option<u32>)> = body
        .answers
        .into_iter()
        .map(|answer| (answer.id, answer.value, answer.stage))
        .collect();
    Ok(json_ok(
        ops::submit_attempt(&state, user.id, parse_id(&id)?, &answers, &key).await?,
    ))
}

pub async fn test(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    JsonOrEmpty(body): JsonOrEmpty<AnswersBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(
        ops::submit_test(&state, user.id, parse_id(&id)?, &body.answers, &key).await?,
    ))
}

pub async fn claim_reward(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(path): Path<RewardPath>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(
        ops::claim_reward(&state, user.id, &path.slug, parse_id(&path.tier)?, &key).await?,
    ))
}

pub async fn quests(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::list_quests(&state, user.id).await?))
}

pub async fn claim_quest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(ops::claim_quest(&state, user.id, parse_id(&id)?, &key).await?))
}
