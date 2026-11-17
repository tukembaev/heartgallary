use std::error::Error;
use std::fmt;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Value};

#[derive(Debug)]
pub struct AppError {
    message: String,
}

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for AppError {}

pub type BoxError = Box<dyn Error + Send + Sync>;

/// HTTP error for the game API. Database details stay in the log.
#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden,
    NotFound,
    BadRequest(String),
    Conflict(Value),
    Locked(Value),
    TooMany,
    Internal(String),
}

impl ApiError {
    pub fn bad(message: impl Into<String>) -> Self {
        Self::BadRequest(message.into())
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("unauthorized"),
            Self::Forbidden => f.write_str("forbidden"),
            Self::NotFound => f.write_str("not found"),
            Self::BadRequest(message) | Self::Internal(message) => f.write_str(message),
            Self::Conflict(body) | Self::Locked(body) => write!(f, "{body}"),
            Self::TooMany => f.write_str("rate limited"),
        }
    }
}

impl Error for ApiError {}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match &self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, json!({"error": "unauthorized"})),
            Self::Forbidden => (StatusCode::FORBIDDEN, json!({"error": "forbidden"})),
            Self::NotFound => (StatusCode::NOT_FOUND, json!({"error": "not_found"})),
            Self::BadRequest(message) => (
                StatusCode::BAD_REQUEST,
                json!({"error": "bad_request", "message": message}),
            ),
            Self::Conflict(body) => (StatusCode::CONFLICT, body.clone()),
            Self::Locked(body) => (StatusCode::LOCKED, body.clone()),
            Self::TooMany => (StatusCode::TOO_MANY_REQUESTS, json!({"error": "rate_limited"})),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, json!({"error": "internal"})),
        };
        if matches!(self, Self::Internal(_)) {
            tracing::error!(error = %self, "request failed");
        }
        (status, Json(body)).into_response()
    }
}

pub fn db(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.code().as_deref() == Some("23505") {
            let message = db_err.message();
            if message.contains("nickname") {
                return ApiError::Conflict(json!({"error": "nickname_taken"}));
            }
            return ApiError::Conflict(json!({"error": "conflict"}));
        }
    }
    tracing::error!(error = %err, "database");
    ApiError::Internal("database error".into())
}
