//! Personal markers and comments. Only the author can read or change them.

use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::access::{self, ArtRef};
use super::{load_receipt, lock_user, post_ledger, save_receipt, Tx};
use crate::error::{db, ApiError};
use crate::state::AppState;

const NOTE_CAP: i64 = 100;

pub async fn list_notes(state: &AppState, user_id: Uuid, artwork_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    require_visible(&mut tx, state, user_id, artwork_id).await?;
    let notes = fetch_notes(&mut tx, user_id, artwork_id).await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"notes": notes}))
}

pub async fn create_note(
    state: &AppState,
    user_id: Uuid,
    artwork_id: Uuid,
    kind: &str,
    x: Option<f64>,
    y: Option<f64>,
    body: &str,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let body = validate(kind, x, y, body)?;
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let stored = format!("note:{user_id}:{idempotency_key}");
    if let Some(saved) = replay(&mut tx, user_id, &stored).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    require_visible(&mut tx, state, user_id, artwork_id).await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM artwork_notes WHERE user_id = $1 AND artwork_id = $2",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if count >= NOTE_CAP {
        return Err(ApiError::Conflict(json!({"error": "note_limit", "max": NOTE_CAP})));
    }
    let id = Uuid::new_v4();
    let row = sqlx::query(
        "INSERT INTO artwork_notes (id, user_id, artwork_id, kind, x, y, body) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         RETURNING id, kind, x, y, body, created_at, updated_at",
    )
    .bind(id)
    .bind(user_id)
    .bind(artwork_id)
    .bind(kind)
    .bind(body.x)
    .bind(body.y)
    .bind(&body.body)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let note = note_json(&row)?;
    let response = json!({"replayed": false, "note": note});
    let posted = post_ledger(
        &mut tx,
        user_id,
        "coins",
        0,
        "note",
        &stored,
        json!({"artwork_id": artwork_id, "note_id": id, "op": "create"}),
    )
    .await?;
    if !posted {
        return Err(ApiError::Conflict(json!({"error": "conflict"})));
    }
    save_receipt(&mut tx, user_id, &stored, &response).await?;
    tx.commit().await.map_err(db)?;
    Ok(response)
}

pub async fn patch_note(
    state: &AppState,
    user_id: Uuid,
    artwork_id: Uuid,
    note_id: Uuid,
    x: Option<Option<f64>>,
    y: Option<Option<f64>>,
    body: Option<&str>,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let stored = format!("note:{user_id}:{idempotency_key}");
    if let Some(saved) = replay(&mut tx, user_id, &stored).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    require_visible(&mut tx, state, user_id, artwork_id).await?;
    let current = sqlx::query(
        "SELECT kind, x, y, body FROM artwork_notes WHERE id = $1 AND artwork_id = $2 AND user_id = $3",
    )
    .bind(note_id)
    .bind(artwork_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let kind: String = current.try_get("kind").map_err(db)?;
    let stored_body: String = current.try_get("body").map_err(db)?;
    let next_x = match x {
        Some(value) => value,
        None => current.try_get("x").map_err(db)?,
    };
    let next_y = match y {
        Some(value) => value,
        None => current.try_get("y").map_err(db)?,
    };
    let next_body = body.unwrap_or(stored_body.as_str());
    let checked = validate(&kind, next_x, next_y, next_body)?;
    let row = sqlx::query(
        "UPDATE artwork_notes SET x = $4, y = $5, body = $6, updated_at = now() \
         WHERE id = $1 AND artwork_id = $2 AND user_id = $3 \
         RETURNING id, kind, x, y, body, created_at, updated_at",
    )
    .bind(note_id)
    .bind(artwork_id)
    .bind(user_id)
    .bind(checked.x)
    .bind(checked.y)
    .bind(&checked.body)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let response = json!({"replayed": false, "note": note_json(&row)?});
    let posted = post_ledger(
        &mut tx,
        user_id,
        "coins",
        0,
        "note",
        &stored,
        json!({"artwork_id": artwork_id, "note_id": note_id, "op": "patch"}),
    )
    .await?;
    if !posted {
        return Err(ApiError::Conflict(json!({"error": "conflict"})));
    }
    save_receipt(&mut tx, user_id, &stored, &response).await?;
    tx.commit().await.map_err(db)?;
    Ok(response)
}

pub async fn delete_note(
    state: &AppState,
    user_id: Uuid,
    artwork_id: Uuid,
    note_id: Uuid,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let stored = format!("note:{user_id}:{idempotency_key}");
    if let Some(saved) = replay(&mut tx, user_id, &stored).await? {
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    require_visible(&mut tx, state, user_id, artwork_id).await?;
    let removed = sqlx::query(
        "DELETE FROM artwork_notes WHERE id = $1 AND artwork_id = $2 AND user_id = $3",
    )
    .bind(note_id)
    .bind(artwork_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    let response = json!({"replayed": false, "deleted": note_id});
    let posted = post_ledger(
        &mut tx,
        user_id,
        "coins",
        0,
        "note",
        &stored,
        json!({"artwork_id": artwork_id, "note_id": note_id, "op": "delete"}),
    )
    .await?;
    if !posted {
        return Err(ApiError::Conflict(json!({"error": "conflict"})));
    }
    save_receipt(&mut tx, user_id, &stored, &response).await?;
    tx.commit().await.map_err(db)?;
    Ok(response)
}

struct Checked {
    x: Option<f64>,
    y: Option<f64>,
    body: String,
}

fn validate(kind: &str, x: Option<f64>, y: Option<f64>, body: &str) -> Result<Checked, ApiError> {
    let body = body.trim().to_string();
    let length = body.chars().count();
    match kind {
        "marker" => {
            let (Some(x), Some(y)) = (x, y) else {
                return Err(ApiError::bad("a marker needs x and y"));
            };
            if !x.is_finite() || !y.is_finite() || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                return Err(ApiError::bad("marker coordinates must be from 0 to 1"));
            }
            if !(1..=240).contains(&length) {
                return Err(ApiError::bad("a marker is 1 to 240 characters"));
            }
            Ok(Checked { x: Some(x), y: Some(y), body })
        }
        "comment" => {
            if x.is_some() || y.is_some() {
                return Err(ApiError::bad("a comment has no coordinates"));
            }
            if !(1..=1000).contains(&length) {
                return Err(ApiError::bad("a comment is 1 to 1000 characters"));
            }
            Ok(Checked { x: None, y: None, body })
        }
        _ => Err(ApiError::bad("kind must be marker or comment")),
    }
}

async fn require_visible(tx: &mut Tx<'_>, state: &AppState, user_id: Uuid, artwork_id: Uuid) -> Result<(), ApiError> {
    let row = sqlx::query(
        "SELECT a.genre_id, g.slug AS genre_slug, a.rarity::text AS rarity, a.depth_level \
         FROM artworks a LEFT JOIN genres g ON g.id = a.genre_id \
         WHERE a.id = $1 AND a.published AND NOT a.hidden",
    )
    .bind(artwork_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let player = access::load_player(&mut **tx, user_id, &state.config).await?;
    let resolved = access::tier_for(
        &player,
        &ArtRef {
            id: artwork_id,
            genre_id: row.try_get("genre_id").map_err(db)?,
            genre_slug: row.try_get("genre_slug").map_err(db)?,
            rarity: row.try_get("rarity").map_err(db)?,
            depth_level: row.try_get("depth_level").map_err(db)?,
        },
        &state.config,
    );
    if resolved.is_teaser() {
        return Err(ApiError::Conflict(json!({"error": "style_locked"})));
    }
    Ok(())
}

async fn fetch_notes(tx: &mut Tx<'_>, user_id: Uuid, artwork_id: Uuid) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT id, kind, x, y, body, created_at, updated_at FROM artwork_notes \
         WHERE user_id = $1 AND artwork_id = $2 ORDER BY created_at",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    rows.iter().map(note_json).collect()
}

fn note_json(row: &sqlx::postgres::PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row.try_get::<Uuid, _>("id").map_err(db)?,
        "kind": row.try_get::<String, _>("kind").map_err(db)?,
        "x": row.try_get::<Option<f64>, _>("x").map_err(db)?,
        "y": row.try_get::<Option<f64>, _>("y").map_err(db)?,
        "body": row.try_get::<String, _>("body").map_err(db)?,
        "created_at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("created_at").map_err(db)?,
        "updated_at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("updated_at").map_err(db)?,
    }))
}

async fn replay(tx: &mut Tx<'_>, user_id: Uuid, key: &str) -> Result<Option<Value>, ApiError> {
    let Some(mut saved) = load_receipt(tx, user_id, key).await? else {
        return Ok(None);
    };
    if let Some(object) = saved.as_object_mut() {
        object.insert("replayed".into(), json!(true));
    }
    Ok(Some(saved))
}
