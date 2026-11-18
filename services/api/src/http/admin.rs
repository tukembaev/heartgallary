use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use super::{json_ok, limit_user};
use crate::error::ApiError;
use crate::ops::{self, require_admin};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DailyBody {
    days: Vec<DailyDay>,
}

#[derive(Debug, Deserialize)]
pub struct DailyDay {
    day: NaiveDate,
    artwork_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ReportBody {
    artwork_id: Option<Uuid>,
    message: String,
}

#[derive(Debug, Deserialize)]
pub struct ResolveBody {
    status: String,
}

pub async fn create_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ReportBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::create_report(&state, user.id, body.artwork_id, &body.message).await?))
}

pub async fn artworks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    Ok(json_ok(ops::admin_artworks(&state, query.q.as_deref()).await?))
}

pub async fn update_artwork(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<Value>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::patch_artwork(&state, id, &body).await?))
}

pub async fn calibrate_styles(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::calibrate_all(&state).await?))
}

pub async fn patch_style(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(body): Json<Value>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::patch_style(&state, &slug, &body).await?))
}

pub async fn daily(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    Ok(json_ok(ops::admin_daily(&state).await?))
}

pub async fn put_daily(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DailyBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    let days: Vec<(NaiveDate, Uuid)> = body.days.into_iter().map(|day| (day.day, day.artwork_id)).collect();
    Ok(json_ok(ops::put_daily(&state, &days).await?))
}

pub async fn reports(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    Ok(json_ok(ops::admin_reports(&state).await?))
}

#[derive(Debug, Default, Deserialize)]
pub struct DryRunQuery {
    #[serde(default)]
    dry_run: bool,
}

pub async fn allocate_unlocks(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DryRunQuery>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    let key = match super::idempotency_key(&headers)? {
        Some(key) => key,
        None if query.dry_run => "dry".to_string(),
        None => return Err(ApiError::bad("idempotency key is required")),
    };
    Ok(json_ok(ops::allocate_unlocks(&state, user.id, query.dry_run, &key).await?))
}

pub async fn update_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(body): Json<ResolveBody>,
) -> Result<Response, ApiError> {
    let user = ops::require_user(&state, &headers).await?;
    require_admin(&user)?;
    limit_user(&state, user.id)?;
    Ok(json_ok(ops::resolve_report(&state, id, &body.status).await?))
}

#[allow(dead_code)]
fn _status() -> Value {
    json!({})
}
