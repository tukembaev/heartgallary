use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::game::open_trail;
use super::{lock_user, Tx};
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn list_friends(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT other_id, status, incoming, p.nickname FROM ( \
            SELECT friend_id AS other_id, status::text AS status, false AS incoming \
            FROM friendships WHERE user_id = $1 \
            UNION ALL \
            SELECT user_id, status::text, true FROM friendships \
            WHERE friend_id = $1 AND status = 'pending' \
         ) f JOIN profiles p ON p.user_id = f.other_id \
         ORDER BY p.nickname",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut friends = Vec::new();
    for row in rows {
        friends.push(json!({
            "user_id": row.try_get::<Uuid, _>("other_id").map_err(db)?,
            "nickname": row.try_get::<String, _>("nickname").map_err(db)?,
            "status": row.try_get::<String, _>("status").map_err(db)?,
            "incoming": row.try_get::<bool, _>("incoming").map_err(db)?,
        }));
    }
    Ok(json!({"friends": friends}))
}

pub async fn create_friend(state: &AppState, user_id: Uuid, nickname: Option<&str>, invite_code: Option<&str>) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let target: Option<Uuid> = if let Some(code) = invite_code.filter(|code| !code.is_empty()) {
        sqlx::query_scalar("SELECT user_id FROM invites WHERE code = $1")
            .bind(code)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?
    } else if let Some(nickname) = nickname.filter(|name| !name.is_empty()) {
        sqlx::query_scalar(
            "SELECT p.user_id FROM profiles p JOIN users u ON u.id = p.user_id \
             WHERE lower(p.nickname) = lower($1) AND u.deleted_at IS NULL",
        )
        .bind(nickname)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
    } else {
        return Err(ApiError::bad("nickname or invite_code is required"));
    };
    let Some(target) = target else {
        return Err(ApiError::NotFound);
    };
    if target == user_id {
        return Err(ApiError::bad("you cannot add yourself"));
    }
    let incoming: Option<String> = sqlx::query_scalar(
        "SELECT status::text FROM friendships WHERE user_id = $1 AND friend_id = $2",
    )
    .bind(target)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if incoming.is_some() {
        accept_pair(&mut tx, user_id, target).await?;
        tx.commit().await.map_err(db)?;
        return Ok(json!({"user_id": target, "status": "accepted"}));
    }
    sqlx::query(
        "INSERT INTO friendships (user_id, friend_id, status) VALUES ($1, $2, 'pending') \
         ON CONFLICT (user_id, friend_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(target)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let status: String = sqlx::query_scalar(
        "SELECT status::text FROM friendships WHERE user_id = $1 AND friend_id = $2",
    )
    .bind(user_id)
    .bind(target)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"user_id": target, "status": status}))
}

pub async fn accept_friend(state: &AppState, user_id: Uuid, requester: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let pending: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM friendships WHERE user_id = $1 AND friend_id = $2 AND status = 'pending')",
    )
    .bind(requester)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !pending {
        let already: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM friendships WHERE user_id = $1 AND friend_id = $2 AND status = 'accepted')",
        )
        .bind(requester)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        if !already {
            return Err(ApiError::NotFound);
        }
    }
    accept_pair(&mut tx, user_id, requester).await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"user_id": requester, "status": "accepted"}))
}

async fn accept_pair(tx: &mut Tx<'_>, user_id: Uuid, requester: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE friendships SET status = 'accepted' WHERE user_id = $1 AND friend_id = $2",
    )
    .bind(requester)
    .bind(user_id)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO friendships (user_id, friend_id, status) VALUES ($1, $2, 'accepted') \
         ON CONFLICT (user_id, friend_id) DO UPDATE SET status = 'accepted'",
    )
    .bind(user_id)
    .bind(requester)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(())
}

pub async fn create_report(state: &AppState, user_id: Uuid, artwork_id: Option<Uuid>, message: &str) -> Result<Value, ApiError> {
    let message = message.trim();
    if message.is_empty() || message.chars().count() > 2000 {
        return Err(ApiError::bad("message is required"));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO reports (user_id, artwork_id, message) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(user_id)
    .bind(artwork_id)
    .bind(message)
    .fetch_one(&state.pool)
    .await
    .map_err(db)?;
    Ok(json!({"id": id, "status": "open"}))
}

pub async fn trail_progress(state: &AppState, user_id: Uuid, slug: &str, day_index: i32, quiz_passed: bool) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let trail = sqlx::query("SELECT id FROM trails WHERE slug = $1")
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or(ApiError::NotFound)?;
    let trail_id: Uuid = trail.try_get("id").map_err(db)?;
    sqlx::query(
        "INSERT INTO trail_progress (user_id, trail_id, day_index, quiz_passed) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id, trail_id) DO UPDATE SET \
           day_index = GREATEST(trail_progress.day_index, EXCLUDED.day_index), \
           quiz_passed = trail_progress.quiz_passed OR EXCLUDED.quiz_passed, \
           updated_at = now()",
    )
    .bind(user_id)
    .bind(trail_id)
    .bind(day_index)
    .bind(quiz_passed)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    let mut pack = Value::Null;
    if quiz_passed {
        let last: Option<i32> = sqlx::query_scalar("SELECT MAX(day_index) FROM trail_days WHERE trail_id = $1")
            .bind(trail_id)
            .fetch_one(&state.pool)
            .await
            .map_err(db)?;
        if last.is_some() && day_index >= last.unwrap_or(0) {
            let artwork: Option<Uuid> = sqlx::query_scalar(
                "SELECT artwork_ids[1] FROM trail_days WHERE trail_id = $1 ORDER BY day_index DESC LIMIT 1",
            )
            .bind(trail_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(db)?;
            if let Some(artwork) = artwork {
                match open_trail(state, user_id, artwork, &format!("trail:{user_id}:{trail_id}")).await {
                    Ok(value) => pack = value,
                    Err(ApiError::Conflict(body)) if body.get("error").and_then(|v| v.as_str()) == Some("no_content") => {}
                    Err(err) => return Err(err),
                }
            }
        }
    }
    Ok(json!({"slug": slug, "day_index": day_index, "quiz_passed": quiz_passed, "pack": pack}))
}
