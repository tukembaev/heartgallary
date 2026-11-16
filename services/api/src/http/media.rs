use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::extract::{Path as AxumPath, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use sqlx::Row;

use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn file(State(state): State<AppState>, AxumPath(path): AxumPath<String>) -> Result<Response, ApiError> {
    let rel = path.trim_start_matches('/');
    let file_path = safe_join(&state.media_dir, rel).ok_or(ApiError::NotFound)?;
    let known: Option<String> = sqlx::query_scalar("SELECT path FROM images WHERE path = $1 LIMIT 1")
        .bind(rel)
        .fetch_optional(&state.pool)
        .await
        .map_err(db)?;
    if known.is_none() {
        return Err(ApiError::NotFound);
    }
    let bytes = match std::fs::read(&file_path) {
        Ok(bytes) => bytes,
        Err(_) => return Err(ApiError::NotFound),
    };
    let content_type = match file_path.extension().and_then(|ext| ext.to_str()) {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "application/octet-stream",
    };
    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        Body::from(bytes),
    )
        .into_response())
}

fn safe_join(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.contains('\0') {
        return None;
    }
    let mut out = root.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

#[allow(dead_code)]
fn _row(row: &sqlx::postgres::PgRow) -> Option<String> {
    row.try_get("path").ok()
}
