//! HTTP surface for Heart Gallery.
//!
//! # Idempotency
//! Mutating routes accept `Idempotency-Key`. The key is stored on
//! `ledger.idempotency_key`, `pack_openings.idempotency_key`, and inside
//! `question_log.reward`. A repeat returns the original result and does not
//! insert a second ledger row. Onboarding coins use the key `onboarding:{user}`.
//! Daily claim is once per UTC date (`daily:{user}:{date}:coins` and `:shards`).
//! The daily 2-card gift is opened inside that claim as `pack_type = daily_gift`
//! and is not paid again by `POST /v1/packs/open`.
//!
//! # Undo
//! `POST /v1/swipes/undo` deletes the latest swipe. `swipes` stores one
//! direction per artwork, so there is no previous direction to restore. If
//! that swipe was `hunt`, the hunt row is removed too.
//!
//! # Rewards
//! Pack rolls, mastery, energy, and coin amounts call `heart-domain`. The
//! client never sends a reward amount. The session cookie is `hg_session`.

mod admin;
mod auth;
mod cards;
mod collection;
mod daily;
mod encyclopedia;
mod friends;
mod health;
mod home;
mod hunts;
mod me;
mod media;
mod museum;
mod packs;
mod paths;
mod search;
mod session;
mod swipes;
mod tasks;
mod trails;

use std::time::Duration;

use axum::extract::FromRequest;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::ApiError;
use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health::health))
        .route("/media/{*path}", get(media::file))
        .route("/v1/session/guest", post(session::guest))
        .route("/v1/auth/magic-link", post(auth::magic_link))
        .route("/v1/auth/verify", post(auth::verify))
        .route("/v1/auth/merge", post(auth::merge))
        .route("/v1/me", get(me::show).patch(me::update).delete(me::remove))
        .route("/v1/me/export", get(me::export))
        .route("/v1/home", get(home::show))
        .route("/v1/tasks/next", post(tasks::next))
        .route("/v1/tasks/answer", post(tasks::answer))
        .route("/v1/daily", get(daily::show))
        .route("/v1/daily/claim", post(daily::claim))
        .route("/v1/packs/open", post(packs::open))
        .route("/v1/packs/odds", get(packs::odds))
        .route("/v1/packs/offers", get(packs::offers).post(packs::buy))
        .route("/v1/cards/craft", post(cards::craft))
        .route("/v1/collection", get(collection::list))
        .route("/v1/collection/catalog", get(collection::catalog))
        .route("/v1/collection/{genre}", get(collection::by_genre))
        .route("/v1/swipes", post(swipes::create))
        .route("/v1/swipes/undo", post(swipes::undo))
        .route("/v1/hunts", get(hunts::list).post(hunts::create))
        .route("/v1/hunts/{id}", delete(hunts::remove))
        .route("/v1/museum/equip", post(museum::equip))
        .route("/v1/museum/{user_id}", get(museum::show))
        .route("/v1/encyclopedia/artworks/{id}", get(encyclopedia::artwork))
        .route(
            "/v1/encyclopedia/artworks/{id}/beacons",
            post(encyclopedia::create_beacon),
        )
        .route(
            "/v1/encyclopedia/artworks/{id}/beacons/{beacon_id}",
            delete(encyclopedia::delete_beacon),
        )
        .route("/v1/encyclopedia/artists/by-qid", get(encyclopedia::artists_by_qid))
        .route("/v1/encyclopedia/artists/{id}", get(encyclopedia::artist))
        .route(
            "/v1/encyclopedia/artists/{id}/favorite",
            post(encyclopedia::favorite).delete(encyclopedia::unfavorite),
        )
        .route("/v1/me/favorite-artists", get(me::favorite_artists))
        .route("/v1/encyclopedia/genres/{id}", get(encyclopedia::genre))
        .route("/v1/search", get(search::show))
        .route("/v1/trails", get(trails::list))
        .route("/v1/trails/{slug}", get(trails::show))
        .route("/v1/trails/{slug}/progress", post(trails::progress))
        .route("/v1/paths", get(paths::list))
        .route("/v1/paths/nodes/{id}", get(paths::node))
        .route("/v1/paths/nodes/{id}/preview", get(paths::preview))
        .route("/v1/paths/nodes/{id}/complete", post(paths::complete))
        .route("/v1/paths/nodes/{id}/attempts", post(paths::start_attempt))
        .route("/v1/paths/attempts/{id}/submit", post(paths::submit_attempt))
        .route("/v1/paths/nodes/{id}/test", post(paths::test))
        .route("/v1/explore/feed", get(collection::feed))
        .route("/v1/paths/{slug}", get(paths::show))
        .route("/v1/paths/{slug}/rewards/{tier}/claim", post(paths::claim_reward))
        .route("/v1/quests/daily", get(paths::quests))
        .route("/v1/quests/daily/{id}/claim", post(paths::claim_quest))
        .route("/v1/friends", get(friends::list).post(friends::create))
        .route("/v1/friends/accept", post(friends::accept))
        .route("/v1/reports", post(admin::create_report))
        .route("/v1/admin/artworks", get(admin::artworks))
        .route("/v1/admin/artworks/{id}", patch(admin::update_artwork))
        .route("/v1/admin/daily", get(admin::daily).put(admin::put_daily))
        .route("/v1/admin/reports", get(admin::reports))
        .route("/v1/admin/reports/{id}", post(admin::update_report))
        .route("/v1/admin/unlocks/allocate", post(admin::allocate_unlocks))
        .layer(tower_http::catch_panic::CatchPanicLayer::new())
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(state)
}

pub fn json_ok(body: Value) -> Response {
    (StatusCode::OK, Json(body)).into_response()
}

pub fn json_cookie(body: Value, cookie: String) -> Response {
    let mut response = json_ok(body);
    if let Ok(value) = axum::http::HeaderValue::from_str(&cookie) {
        response.headers_mut().insert(axum::http::header::SET_COOKIE, value);
    }
    response
}

pub fn idempotency_key(headers: &HeaderMap) -> Result<Option<String>, ApiError> {
    let Some(value) = headers.get("idempotency-key") else {
        return Ok(None);
    };
    let text = value.to_str().map_err(|_| ApiError::bad("invalid idempotency key"))?.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.len() > 120 || !text.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.')) {
        return Err(ApiError::bad("invalid idempotency key"));
    }
    Ok(Some(text.to_string()))
}

pub fn limit_user(state: &AppState, user: uuid::Uuid) -> Result<(), ApiError> {
    state.limiter.hit(&format!("mut:{user}"), 120, Duration::from_secs(60))
}

/// JSON body, or `T::default()` when the body is empty.
pub struct JsonOrEmpty<T>(pub T);

impl<S, T> FromRequest<S> for JsonOrEmpty<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Default + 'static,
{
    type Rejection = ApiError;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = axum::body::Bytes::from_request(req, state)
            .await
            .map_err(|_| ApiError::bad("body"))?;
        if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
            return Ok(JsonOrEmpty(T::default()));
        }
        serde_json::from_slice(&bytes).map(JsonOrEmpty).map_err(|err| ApiError::bad(err.to_string()))
    }
}
