use chrono::NaiveDate;
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::lock_user;
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn admin_artworks(state: &AppState, query: Option<&str>) -> Result<Value, ApiError> {
    let pattern = query.map(|q| format!("%{}%", q.trim().replace('%', "").replace('_', "")));
    let rows = sqlx::query(
        "SELECT id, title_ru, title_en, rarity::text AS rarity, description_ru, published, hidden, license, source_url \
         FROM artworks \
         WHERE $1::text IS NULL OR title_ru ILIKE $1 OR COALESCE(title_en, '') ILIKE $1 \
         ORDER BY title_ru LIMIT 100",
    )
    .bind(pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut artworks = Vec::new();
    for row in rows {
        artworks.push(artwork_json(&row)?);
    }
    Ok(json!({"artworks": artworks}))
}

pub async fn patch_artwork(state: &AppState, id: Uuid, body: &Value) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM artworks WHERE id = $1)")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    if let Some(rarity) = body.get("rarity").and_then(|v| v.as_str()) {
        if !matches!(rarity, "common" | "rare" | "epic" | "legendary") {
            return Err(ApiError::bad("invalid rarity"));
        }
        sqlx::query("UPDATE artworks SET rarity = $2::rarity WHERE id = $1")
            .bind(id)
            .bind(rarity)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(description) = body.get("description_ru").and_then(|v| v.as_str()) {
        sqlx::query("UPDATE artworks SET description_ru = $2 WHERE id = $1")
            .bind(id)
            .bind(description)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(published) = body.get("published").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE artworks SET published = $2 WHERE id = $1")
            .bind(id)
            .bind(published)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(hidden) = body.get("hidden").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE artworks SET hidden = $2 WHERE id = $1")
            .bind(id)
            .bind(hidden)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let row = sqlx::query(
        "SELECT id, title_ru, title_en, rarity::text AS rarity, description_ru, published, hidden, license, source_url \
         FROM artworks WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    artwork_json(&row)
}

fn artwork_json(row: &sqlx::postgres::PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row.try_get::<Uuid, _>("id").map_err(db)?,
        "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
        "title_en": row.try_get::<Option<String>, _>("title_en").map_err(db)?,
        "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
        "description_ru": row.try_get::<Option<String>, _>("description_ru").map_err(db)?,
        "published": row.try_get::<bool, _>("published").map_err(db)?,
        "hidden": row.try_get::<bool, _>("hidden").map_err(db)?,
        "license": row.try_get::<Option<String>, _>("license").map_err(db)?,
        "source_url": row.try_get::<Option<String>, _>("source_url").map_err(db)?,
    }))
}

pub async fn admin_daily(state: &AppState) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT day, artwork_id FROM daily_challenges ORDER BY day",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut days = Vec::new();
    for row in rows {
        days.push(json!({
            "day": row.try_get::<NaiveDate, _>("day").map_err(db)?,
            "artwork_id": row.try_get::<Uuid, _>("artwork_id").map_err(db)?,
        }));
    }
    Ok(json!({"days": days}))
}

pub async fn put_daily(state: &AppState, days: &[(NaiveDate, Uuid)]) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    for (day, artwork_id) in days {
        sqlx::query(
            "INSERT INTO daily_challenges (day, artwork_id) VALUES ($1, $2) \
             ON CONFLICT (day) DO UPDATE SET artwork_id = EXCLUDED.artwork_id",
        )
        .bind(day)
        .bind(artwork_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    admin_daily(state).await
}

pub async fn admin_reports(state: &AppState) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT id, user_id, artwork_id, message, status, created_at FROM reports ORDER BY created_at DESC LIMIT 200",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut reports = Vec::new();
    for row in rows {
        reports.push(report_json(&row)?);
    }
    Ok(json!({"reports": reports}))
}

pub async fn resolve_report(state: &AppState, id: Uuid, status: &str) -> Result<Value, ApiError> {
    if !matches!(status, "open" | "resolved" | "dismissed") {
        return Err(ApiError::bad("status must be open, resolved, or dismissed"));
    }
    let row = sqlx::query(
        "UPDATE reports SET status = $2 WHERE id = $1 \
         RETURNING id, user_id, artwork_id, message, status, created_at",
    )
    .bind(id)
    .bind(status)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::NotFound);
    };
    report_json(&row)
}

fn report_json(row: &sqlx::postgres::PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row.try_get::<Uuid, _>("id").map_err(db)?,
        "user_id": row.try_get::<Uuid, _>("user_id").map_err(db)?,
        "artwork_id": row.try_get::<Option<Uuid>, _>("artwork_id").map_err(db)?,
        "message": row.try_get::<String, _>("message").map_err(db)?,
        "status": row.try_get::<String, _>("status").map_err(db)?,
        "created_at": row.try_get::<chrono::DateTime<chrono::Utc>, _>("created_at").map_err(db)?,
    }))
}

pub async fn create_beacon(
    state: &AppState,
    artwork_id: Uuid,
    x: f64,
    y: f64,
    text: &str,
) -> Result<Value, ApiError> {
    let body = text.trim();
    let length = body.chars().count();
    if length == 0 || length > 240 {
        return Err(ApiError::bad("invalid beacon"));
    }
    if !x.is_finite() || !y.is_finite() || !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
        return Err(ApiError::bad("invalid beacon"));
    }
    let visible: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM artworks WHERE id = $1 AND published AND NOT hidden)",
    )
    .bind(artwork_id)
    .fetch_one(&state.pool)
    .await
    .map_err(db)?;
    if !visible {
        return Err(ApiError::NotFound);
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO artwork_beacons (id, artwork_id, x, y, body) VALUES ($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(artwork_id)
        .bind(x)
        .bind(y)
        .bind(body)
        .execute(&state.pool)
        .await
        .map_err(db)?;
    Ok(json!({ "id": id, "x": x, "y": y, "text": body }))
}

pub async fn delete_beacon(state: &AppState, artwork_id: Uuid, beacon_id: Uuid) -> Result<Value, ApiError> {
    let removed = sqlx::query("DELETE FROM artwork_beacons WHERE id = $1 AND artwork_id = $2")
        .bind(beacon_id)
        .bind(artwork_id)
        .execute(&state.pool)
        .await
        .map_err(db)?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(json!({ "ok": true }))
}

pub async fn _touch_admin(state: &AppState, user_id: Uuid) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    tx.commit().await.map_err(db)?;
    Ok(())
}
