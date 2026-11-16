use std::time::Duration;

use axum::extract::State;
use axum::response::Response;

use crate::error::ApiError;
use crate::ops;
use crate::state::AppState;

use super::json_cookie;

pub async fn guest(State(state): State<AppState>) -> Result<Response, ApiError> {
    state.limiter.hit("guest", 30, Duration::from_secs(60))?;
    let (profile, cookie) = ops::create_guest(&state).await?;
    Ok(json_cookie(profile, cookie))
}
