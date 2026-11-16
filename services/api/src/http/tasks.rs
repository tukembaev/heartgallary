use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;
use uuid::Uuid;

use super::{idempotency_key, json_ok, limit_user, JsonOrEmpty};
use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

#[derive(Debug, Default, Deserialize)]
pub struct NextBody {
    mode: Option<String>,
    #[serde(default)]
    onboarding: bool,
}

#[derive(Debug, Deserialize)]
pub struct AnswerBody {
    question_id: Uuid,
    option_id: Option<String>,
    text: Option<String>,
}

pub async fn next(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonOrEmpty(body): JsonOrEmpty<NextBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::next_question(&state, user.id, body.mode.as_deref(), body.onboarding).await?))
}

pub async fn answer(
    State(state): State<AppState>,
    headers: HeaderMap,
    axum::Json(body): axum::Json<AnswerBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = idempotency_key(&headers)?;
    Ok(json_ok(
        ops::answer(&state, user.id, body.question_id, body.option_id, body.text, key).await?,
    ))
}
