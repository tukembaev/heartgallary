use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde::Serialize;

#[derive(Serialize)]
pub struct HealthBody {
    ok: bool,
}

pub async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(HealthBody { ok: true }))
}
