//! Opened styles, collection points, and the calibrated coin-or-points gate.

use std::collections::HashMap;

use heart_domain::{calibrate, collection_points, StyleCard};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use super::knowledge;
use super::{balance, load_receipt, lock_user, post_ledger, save_receipt, track, Tx};
use crate::engine;
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn list_styles(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let styles = gather_styles(state, user_id, true).await?;
    Ok(json!({"styles": styles}))
}

/// Per-style stats for a profile the museum privacy check has already allowed.
/// Points, unique counts, knowledge, and path progress only.
pub(crate) async fn profile_styles(state: &AppState, user_id: Uuid) -> Result<Vec<Value>, ApiError> {
    gather_styles(state, user_id, false).await
}

async fn gather_styles(state: &AppState, user_id: Uuid, owner: bool) -> Result<Vec<Value>, ApiError> {
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let published = knowledge::published_xp_by_genre(&mut conn, &state.config).await?;
    let rows = sqlx::query(
        "SELECT g.id, g.slug, g.name_ru, g.description_ru, \
                sp.slug AS path_slug, sp.title_ru AS path_title, sp.blurb_ru, \
                us.opened_via, \
                r.computed_threshold, r.threshold_override, r.pass_chance, r.gamble_viable, r.coin_price_override, \
                sk.xp AS knowledge_xp, \
                (SELECT COUNT(*) FROM artworks a \
                  WHERE a.genre_id = g.id AND a.published AND NOT a.hidden) AS works_total, \
                (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
                  WHERE c.user_id = $1 AND a.genre_id = g.id AND c.count >= 1) AS works_owned, \
                (SELECT COUNT(*) FROM path_sections s WHERE s.path_id = sp.id) AS sections_total, \
                (SELECT COUNT(*) FROM path_sections s \
                  WHERE sp.id IS NOT NULL AND s.path_id = sp.id AND EXISTS ( \
                    SELECT 1 FROM path_nodes n \
                    JOIN path_node_progress p ON p.node_id = n.id \
                    WHERE n.section_id = s.id AND n.kind = 'exam' \
                      AND p.user_id = $1 AND p.state = 'credited' \
                      AND n.position = ( \
                        SELECT MAX(n2.position) FROM path_nodes n2 \
                        WHERE n2.section_id = s.id AND n2.kind = 'exam' \
                      ) \
                  )) AS sections_done, \
                COALESCE((SELECT xp FROM path_xp x WHERE x.path_id = sp.id AND x.user_id = $1), 0) AS path_xp \
         FROM genres g \
         LEFT JOIN style_paths sp ON sp.genre_id = g.id AND sp.published \
         LEFT JOIN user_styles us ON us.user_id = $1 AND us.genre_id = g.id \
         LEFT JOIN style_unlock_rules r ON r.genre_id = g.id \
         LEFT JOIN style_knowledge sk ON sk.user_id = $1 AND sk.genre_id = g.id \
         ORDER BY g.sort_order, g.name_ru",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let points = points_by_genre(&mut conn, user_id, &state.config).await?;
    let examples = if owner {
        examples_by_genre(&mut conn).await?
    } else {
        HashMap::new()
    };
    let mut styles = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let path_slug: Option<String> = row.try_get("path_slug").map_err(db)?;
        let opened_via: Option<String> = row.try_get("opened_via").map_err(db)?;
        let threshold = row
            .try_get::<Option<i32>, _>("threshold_override")
            .map_err(db)?
            .or(row.try_get::<Option<i32>, _>("computed_threshold").map_err(db)?);
        let price = row
            .try_get::<Option<i32>, _>("coin_price_override")
            .map_err(db)?
            .unwrap_or(i32::try_from(state.config.style.coin_price).unwrap_or(i32::MAX));
        let knowledge_xp: Option<i32> = row.try_get("knowledge_xp").map_err(db)?;
        let published_node_xp = published.get(&id).copied().unwrap_or(0);
        let level = knowledge::level_of(knowledge_xp, published_node_xp, &state.config);
        let (level_start_xp, level_end_xp) = knowledge::level_span(level, published_node_xp, &state.config);
        let knowledge_body = json!({
            "xp": knowledge_xp.unwrap_or(0).max(0),
            "level": level,
            "level_start_xp": level_start_xp,
            "level_end_xp": level_end_xp,
        });
        let pass_chance: Option<f32> = row.try_get("pass_chance").map_err(db)?;
        let path = path_slug.as_ref().map(|slug| {
            json!({
                "slug": slug,
                "title": row.try_get::<Option<String>, _>("path_title").ok().flatten(),
                "sections_done": row.try_get::<i64, _>("sections_done").unwrap_or(0),
                "sections_total": row.try_get::<i64, _>("sections_total").unwrap_or(0),
                "xp": row.try_get::<i32, _>("path_xp").unwrap_or(0),
            })
        });
        let slug: String = row.try_get("slug").map_err(db)?;
        let title: String = row.try_get("name_ru").map_err(db)?;
        let status = if path_slug.is_some() { "ready" } else { "soon" };
        let owned: i64 = row.try_get("works_owned").map_err(db)?;
        let total: i64 = row.try_get("works_total").map_err(db)?;
        let style_points = points.get(&id).copied().unwrap_or(0);
        if owner {
            let description = style_description(
                path_slug.is_some(),
                row.try_get("blurb_ru").map_err(db)?,
                row.try_get("description_ru").map_err(db)?,
            );
            let works = examples.get(&id).cloned().unwrap_or_default();
            styles.push(json!({
                "id": id,
                "slug": slug,
                "title": title,
                "status": status,
                "description": description,
                "examples": works,
                "path": path,
                "opened": opened_via.is_some(),
                "opened_via": opened_via,
                "points": style_points,
                "threshold": threshold,
                "owned": owned,
                "total": total,
                "coin_price": price,
                "pass_chance": pass_chance.map(f64::from),
                "gamble_viable": row.try_get::<Option<bool>, _>("gamble_viable").map_err(db)?,
                "knowledge": knowledge_body,
            }));
        } else {
            styles.push(json!({
                "id": id,
                "slug": slug,
                "title": title,
                "status": status,
                "path": path,
                "points": style_points,
                "threshold": threshold,
                "owned": owned,
                "total": total,
                "knowledge": knowledge_body,
            }));
        }
    }
    Ok(styles)
}

const BLURB_STUB: &str = "Материал готовится";

/// Published path blurb, unless it is missing or the seed stub.
/// Otherwise the genre text already stored on `genres.description_ru`.
fn style_description(has_path: bool, blurb: Option<String>, genre_text: Option<String>) -> Option<String> {
    if has_path {
        if let Some(blurb) = blurb {
            let trimmed = blurb.trim();
            if !trimmed.is_empty() && trimmed != BLURB_STUB {
                return Some(trimmed.to_string());
            }
        }
    }
    genre_text.and_then(|text| {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

async fn examples_by_genre(conn: &mut sqlx::PgConnection) -> Result<HashMap<Uuid, Vec<Value>>, ApiError> {
    let rows = sqlx::query(
        "SELECT genre_id, id, title_ru, path FROM ( \
            SELECT a.genre_id, a.id, a.title_ru, img.path, \
                   ROW_NUMBER() OVER ( \
                     PARTITION BY a.genre_id \
                     ORDER BY a.fame_score DESC, a.title_ru, a.id \
                   ) AS n \
            FROM artworks a \
            JOIN LATERAL ( \
              SELECT path FROM images \
              WHERE artwork_id = a.id AND role = 'thumb' \
              LIMIT 1 \
            ) img ON true \
            WHERE a.published AND NOT a.hidden AND a.genre_id IS NOT NULL \
         ) ranked \
         WHERE n <= 3 \
         ORDER BY genre_id, n",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut grouped: HashMap<Uuid, Vec<Value>> = HashMap::new();
    for row in rows {
        let genre: Uuid = row.try_get("genre_id").map_err(db)?;
        let path: String = row.try_get("path").map_err(db)?;
        grouped.entry(genre).or_default().push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "title": row.try_get::<String, _>("title_ru").map_err(db)?,
            "image_url": super::media_url(&path),
        }));
    }
    Ok(grouped)
}

pub async fn open_style(
    state: &AppState,
    user_id: Uuid,
    slug: &str,
    method: &str,
    idempotency_key: &str,
) -> Result<Value, ApiError> {
    if !matches!(method, "starter" | "coins" | "points") {
        return Err(ApiError::bad("method must be starter, coins, or points"));
    }
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let genre = sqlx::query("SELECT id, slug, name_ru FROM genres WHERE slug = $1")
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?
        .ok_or(ApiError::NotFound)?;
    let genre_id: Uuid = genre.try_get("id").map_err(db)?;
    let stored = format!("style_unlock:{user_id}:{genre_id}:{idempotency_key}");
    if let Some(mut saved) = load_receipt(&mut tx, user_id, &stored).await? {
        if let Some(object) = saved.as_object_mut() {
            object.insert("replayed".into(), json!(true));
        }
        tx.commit().await.map_err(db)?;
        return Ok(saved);
    }
    let published: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM style_paths WHERE genre_id = $1 AND published)",
    )
    .bind(genre_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if !published {
        return Err(conflict("not_ready"));
    }
    let already: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_styles WHERE user_id = $1 AND genre_id = $2)",
    )
    .bind(user_id)
    .bind(genre_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if already {
        return Err(conflict("already_open"));
    }
    let price = coin_price(&mut tx, genre_id, &state.config).await?;
    let points = genre_points(&mut tx, user_id, genre_id, &state.config).await?;
    let mut cost = 0i64;
    match method {
        "starter" => {
            let opened: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_styles WHERE user_id = $1")
                .bind(user_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?;
            if opened > 0 {
                return Err(conflict("starter_not_allowed"));
            }
        }
        "coins" => {
            let have = balance(&mut tx, user_id, "coins").await?;
            if have < i64::from(price) {
                return Err(ApiError::Conflict(json!({
                    "error": "not_enough_coins",
                    "need": price,
                    "have": have,
                })));
            }
            cost = i64::from(price);
        }
        "points" => {
            let threshold = player_threshold(&mut tx, genre_id).await?;
            let Some(need) = threshold else {
                return Err(ApiError::Conflict(json!({"error": "not_enough_points", "have": points})));
            };
            if points < need {
                return Err(ApiError::Conflict(json!({
                    "error": "not_enough_points",
                    "need": need,
                    "have": points,
                })));
            }
        }
        _ => return Err(ApiError::bad("method must be starter, coins, or points")),
    }
    sqlx::query(
        "INSERT INTO user_styles (user_id, genre_id, opened_via) VALUES ($1, $2, $3)",
    )
    .bind(user_id)
    .bind(genre_id)
    .bind(method)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let paid = post_ledger(
        &mut tx,
        user_id,
        "coins",
        -cost,
        "style_unlock",
        &stored,
        json!({"genre_id": genre_id, "method": method}),
    )
    .await?;
    if !paid {
        return Err(ApiError::Conflict(json!({"error": "conflict"})));
    }
    let coins = balance(&mut tx, user_id, "coins").await?;
    track(
        &mut tx,
        user_id,
        "style_open",
        json!({"slug": slug, "method": method, "genre_id": genre_id}),
    )
    .await?;
    let body = json!({
        "replayed": false,
        "slug": genre.try_get::<String, _>("slug").map_err(db)?,
        "title": genre.try_get::<String, _>("name_ru").map_err(db)?,
        "method": method,
        "opened_via": method,
        "cost": cost,
        "coins": coins,
        "points": points,
    });
    save_receipt(&mut tx, user_id, &stored, &body).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

/// Recomputes a genre when its pool or the active economy version changed.
/// An empty pool is skipped. A domain error is logged and does not stop the others.
pub async fn refresh_calibration(state: &AppState, force: bool) -> Result<i64, ApiError> {
    let genres = sqlx::query("SELECT id, slug FROM genres ORDER BY sort_order")
        .fetch_all(&state.pool)
        .await
        .map_err(db)?;
    let mut updated = 0i64;
    for genre in genres {
        let genre_id: Uuid = genre.try_get("id").map_err(db)?;
        let slug: String = genre.try_get("slug").map_err(db)?;
        match refresh_one(state, genre_id, &slug, force).await {
            Ok(true) => updated += 1,
            Ok(false) => {}
            Err(err) => tracing::warn!(%slug, error = %err, "style calibration skipped"),
        }
    }
    Ok(updated)
}

pub async fn calibrate_all(state: &AppState) -> Result<Value, ApiError> {
    let updated = refresh_calibration(state, true).await?;
    Ok(json!({"updated": updated}))
}

pub async fn patch_style(state: &AppState, slug: &str, body: &Value) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let genre_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM genres WHERE slug = $1")
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
    let Some(genre_id) = genre_id else {
        return Err(ApiError::NotFound);
    };
    if let Some(published) = body.get("published") {
        let flag = published.as_bool().ok_or_else(|| ApiError::bad("published must be a boolean"))?;
        let paths: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM style_paths WHERE genre_id = $1")
            .bind(genre_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if flag && paths == 0 {
            return Err(conflict("not_ready"));
        }
        if flag {
            sqlx::query(
                "UPDATE style_paths SET published = true \
                 WHERE id = ( \
                   SELECT id FROM style_paths WHERE genre_id = $1 \
                   ORDER BY published DESC, sort_order, title_ru LIMIT 1 \
                 )",
            )
            .bind(genre_id)
            .execute(&mut *tx)
            .await
            .map_err(publish_err)?;
        } else {
            sqlx::query("UPDATE style_paths SET published = false WHERE genre_id = $1")
                .bind(genre_id)
                .execute(&mut *tx)
                .await
                .map_err(db)?;
        }
    }
    let threshold = optional_positive(body, "threshold_override")?;
    let coin_price = optional_positive(body, "coin_price_override")?;
    if threshold.is_some() || coin_price.is_some() {
        apply_overrides(&mut tx, state, genre_id, threshold, coin_price).await?;
    }
    let published: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM style_paths WHERE genre_id = $1 AND published)",
    )
    .bind(genre_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let rules = sqlx::query(
        "SELECT threshold_override, coin_price_override FROM style_unlock_rules WHERE genre_id = $1",
    )
    .bind(genre_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    let (threshold_override, coin_price_override) = match rules {
        Some(row) => (
            row.try_get::<Option<i32>, _>("threshold_override").map_err(db)?,
            row.try_get::<Option<i32>, _>("coin_price_override").map_err(db)?,
        ),
        None => (None, None),
    };
    Ok(json!({
        "slug": slug,
        "published": published,
        "threshold_override": threshold_override,
        "coin_price_override": coin_price_override,
    }))
}

async fn refresh_one(state: &AppState, genre_id: Uuid, slug: &str, force: bool) -> Result<bool, ApiError> {
    let rows = sqlx::query(
        "SELECT id::text AS id, rarity::text AS rarity FROM artworks \
         WHERE genre_id = $1 AND published AND NOT hidden ORDER BY id",
    )
    .bind(genre_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    if rows.is_empty() {
        tracing::warn!(%slug, "style has an empty card pool; calibration left unchanged");
        return Ok(false);
    }
    let mut lines = Vec::with_capacity(rows.len());
    let mut pool = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id").map_err(db)?;
        let rarity: String = row.try_get("rarity").map_err(db)?;
        lines.push(format!("{id}:{rarity}"));
        pool.push(StyleCard::new(id, engine::parse_rarity(&rarity)));
    }
    lines.sort();
    let mut hasher = Sha256::new();
    for line in &lines {
        hasher.update(line.as_bytes());
        hasher.update(b"\n");
    }
    let stamp = hex::encode(hasher.finalize());
    let version = i32::try_from(state.config.version).unwrap_or(i32::MAX);
    if !force {
        let stored = sqlx::query(
            "SELECT economy_version, catalog_stamp FROM style_unlock_rules WHERE genre_id = $1",
        )
        .bind(genre_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(db)?;
        if let Some(stored) = stored {
            let stored_version: i32 = stored.try_get("economy_version").map_err(db)?;
            let stored_stamp: String = stored.try_get("catalog_stamp").map_err(db)?;
            if stored_version == version && stored_stamp == stamp {
                return Ok(false);
            }
        }
    }
    let result = match calibrate(&pool, &state.config) {
        Ok(result) => result,
        Err(err) => {
            tracing::warn!(%slug, error = %err, "style calibration failed");
            return Ok(false);
        }
    };
    sqlx::query(
        "INSERT INTO style_unlock_rules ( \
            genre_id, computed_threshold, pass_chance, mean_points, pool_size, pool_points, \
            budget_coins, economy_version, catalog_stamp, gamble_viable, computed_at \
         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, now()) \
         ON CONFLICT (genre_id) DO UPDATE SET \
            computed_threshold = EXCLUDED.computed_threshold, \
            pass_chance = EXCLUDED.pass_chance, \
            mean_points = EXCLUDED.mean_points, \
            pool_size = EXCLUDED.pool_size, \
            pool_points = EXCLUDED.pool_points, \
            budget_coins = EXCLUDED.budget_coins, \
            economy_version = EXCLUDED.economy_version, \
            catalog_stamp = EXCLUDED.catalog_stamp, \
            gamble_viable = EXCLUDED.gamble_viable, \
            computed_at = now()",
    )
    .bind(genre_id)
    .bind(i32::try_from(result.threshold).unwrap_or(i32::MAX))
    .bind(result.pass_chance as f32)
    .bind(result.mean_points as f32)
    .bind(i32::try_from(result.pool_size).unwrap_or(i32::MAX))
    .bind(i32::try_from(result.pool_points).unwrap_or(i32::MAX))
    .bind(i32::try_from(result.budget_coins).unwrap_or(i32::MAX))
    .bind(version)
    .bind(stamp)
    .bind(result.gamble_viable)
    .execute(&state.pool)
    .await
    .map_err(db)?;
    Ok(true)
}

async fn apply_overrides(
    tx: &mut Tx<'_>,
    state: &AppState,
    genre_id: Uuid,
    threshold: Option<Option<i32>>,
    coin_price: Option<Option<i32>>,
) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM style_unlock_rules WHERE genre_id = $1)")
        .bind(genre_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    if !exists {
        sqlx::query(
            "INSERT INTO style_unlock_rules ( \
                genre_id, computed_threshold, pass_chance, mean_points, pool_size, pool_points, \
                budget_coins, economy_version, catalog_stamp, gamble_viable, threshold_override, coin_price_override \
             ) VALUES ($1, 1, 0, 0, 0, 0, 0, $2, '', false, $3, $4)",
        )
        .bind(genre_id)
        .bind(i32::try_from(state.config.version).unwrap_or(0))
        .bind(threshold.flatten())
        .bind(coin_price.flatten())
        .execute(&mut **tx)
        .await
        .map_err(db)?;
        return Ok(());
    }
    if let Some(value) = threshold {
        sqlx::query("UPDATE style_unlock_rules SET threshold_override = $2 WHERE genre_id = $1")
            .bind(genre_id)
            .bind(value)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
    }
    if let Some(value) = coin_price {
        sqlx::query("UPDATE style_unlock_rules SET coin_price_override = $2 WHERE genre_id = $1")
            .bind(genre_id)
            .bind(value)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

fn optional_positive(body: &Value, key: &str) -> Result<Option<Option<i32>>, ApiError> {
    if !body.as_object().is_some_and(|object| object.contains_key(key)) {
        return Ok(None);
    }
    match &body[key] {
        Value::Null => Ok(Some(None)),
        Value::Number(number) => {
            let value = number.as_i64().ok_or_else(|| ApiError::bad(format!("{key} must be a positive integer")))?;
            if value <= 0 || value > i64::from(i32::MAX) {
                return Err(ApiError::bad(format!("{key} must be a positive integer")));
            }
            Ok(Some(Some(value as i32)))
        }
        _ => Err(ApiError::bad(format!("{key} must be a positive integer or null"))),
    }
}

async fn coin_price(tx: &mut Tx<'_>, genre_id: Uuid, cfg: &heart_domain::Config) -> Result<u32, ApiError> {
    let override_price: Option<i32> = sqlx::query_scalar(
        "SELECT coin_price_override FROM style_unlock_rules WHERE genre_id = $1",
    )
    .bind(genre_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .flatten();
    Ok(override_price.map(|value| value.max(0) as u32).filter(|value| *value > 0).unwrap_or(cfg.style.coin_price))
}

async fn player_threshold(tx: &mut Tx<'_>, genre_id: Uuid) -> Result<Option<u32>, ApiError> {
    let row = sqlx::query(
        "SELECT computed_threshold, threshold_override FROM style_unlock_rules WHERE genre_id = $1",
    )
    .bind(genre_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let value = row
        .try_get::<Option<i32>, _>("threshold_override")
        .map_err(db)?
        .unwrap_or(row.try_get::<i32, _>("computed_threshold").map_err(db)?);
    Ok(Some(value.max(0) as u32))
}

async fn genre_points(tx: &mut Tx<'_>, user_id: Uuid, genre_id: Uuid, cfg: &heart_domain::Config) -> Result<u32, ApiError> {
    let rows = sqlx::query(
        "SELECT c.artwork_id::text AS artwork_id, c.rarity::text AS rarity \
         FROM cards c JOIN artworks a ON a.id = c.artwork_id \
         WHERE c.user_id = $1 AND a.genre_id = $2 AND c.count >= 1",
    )
    .bind(user_id)
    .bind(genre_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let cards = rows.iter().map(|row| {
        let id: String = row.try_get("artwork_id").unwrap_or_default();
        let rarity: String = row.try_get("rarity").unwrap_or_default();
        (id, engine::parse_rarity(&rarity))
    });
    let pairs: Vec<(String, heart_domain::Rarity)> = cards.collect();
    Ok(collection_points(pairs.iter().map(|(id, rarity)| (id.as_str(), *rarity)), cfg))
}

async fn points_by_genre(
    conn: &mut sqlx::PgConnection,
    user_id: Uuid,
    cfg: &heart_domain::Config,
) -> Result<HashMap<Uuid, u32>, ApiError> {
    let rows = sqlx::query(
        "SELECT a.genre_id, c.artwork_id::text AS artwork_id, c.rarity::text AS rarity \
         FROM cards c JOIN artworks a ON a.id = c.artwork_id \
         WHERE c.user_id = $1 AND c.count >= 1 AND a.genre_id IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut grouped: HashMap<Uuid, Vec<(String, heart_domain::Rarity)>> = HashMap::new();
    for row in rows {
        let genre: Uuid = row.try_get("genre_id").map_err(db)?;
        grouped.entry(genre).or_default().push((
            row.try_get("artwork_id").map_err(db)?,
            engine::parse_rarity(&row.try_get::<String, _>("rarity").map_err(db)?),
        ));
    }
    let mut points = HashMap::new();
    for (genre, cards) in grouped {
        points.insert(
            genre,
            collection_points(cards.iter().map(|(id, rarity)| (id.as_str(), *rarity)), cfg),
        );
    }
    Ok(points)
}

fn conflict(code: &str) -> ApiError {
    ApiError::Conflict(json!({"error": code}))
}

fn publish_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.constraint() == Some("style_paths_published_genre_idx") {
            return ApiError::Conflict(json!({"error": "conflict", "message": "a path for this style is already published"}));
        }
    }
    db(err)
}
