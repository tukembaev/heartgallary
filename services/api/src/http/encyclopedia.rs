use axum::extract::{Path, Query, State};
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
pub struct NoteBody {
    kind: String,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    body: String,
}

#[derive(Debug, Deserialize)]
pub struct NotePatch {
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    x: Option<Option<f64>>,
    #[serde(default)]
    y: Option<Option<f64>>,
}

fn require_key(headers: &HeaderMap) -> Result<String, ApiError> {
    idempotency_key(headers)?.ok_or_else(|| ApiError::bad("idempotency key is required"))
}

pub async fn artwork(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::artwork(&state, viewer.map(|user| user.id), id).await?))
}

pub async fn artist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::artist(&state, viewer.map(|user| user.id), id).await?))
}

#[derive(Debug, Deserialize)]
pub struct QidQuery {
    qids: Option<String>,
}

pub async fn artists_by_qid(
    State(state): State<AppState>,
    Query(query): Query<QidQuery>,
) -> Result<Response, ApiError> {
    Ok(json_ok(ops::artists_by_qid(&state, &clean_qids(query.qids.as_deref().unwrap_or(""))?).await?))
}

pub async fn favorite(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::set_favorite_artist(&state, user.id, id, true).await?))
}

pub async fn unfavorite(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::set_favorite_artist(&state, user.id, id, false).await?))
}

fn clean_qids(raw: &str) -> Result<Vec<String>, ApiError> {
    let mut qids = Vec::new();
    for part in raw.split([',', '|', ' ']) {
        let qid = part.trim();
        if qid.is_empty() {
            continue;
        }
        let body = qid.strip_prefix('Q').unwrap_or("");
        if body.is_empty() || body.len() > 12 || !body.chars().all(|ch| ch.is_ascii_digit()) {
            return Err(ApiError::bad("invalid qid"));
        }
        if !qids.iter().any(|item: &String| item == qid) {
            qids.push(qid.to_string());
        }
        if qids.len() > 50 {
            return Err(ApiError::bad("too many qids"));
        }
    }
    Ok(qids)
}

pub async fn list_notes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    Ok(json_ok(ops::list_notes(&state, user.id, id).await?))
}

pub async fn create_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<NoteBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(
        ops::create_note(&state, user.id, id, &body.kind, body.x, body.y, &body.body, &key).await?,
    ))
}

pub async fn patch_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, note_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<NotePatch>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(
        ops::patch_note(
            &state,
            user.id,
            id,
            note_id,
            body.x,
            body.y,
            body.body.as_deref(),
            &key,
        )
        .await?,
    ))
}

pub async fn delete_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((id, note_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    let key = require_key(&headers)?;
    Ok(json_ok(ops::delete_note(&state, user.id, id, note_id, &key).await?))
}

pub async fn genre(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let viewer = ops::maybe_user(&state, &headers).await?;
    Ok(json_ok(ops::genre(&state, viewer.map(|user| user.id), &id).await?))
}
