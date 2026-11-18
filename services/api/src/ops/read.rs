use chrono::{Duration, Utc};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::{ensure_shell, load_energy, media_url, profile_json, save_energy, save_mastery, year_label, Tx};
use crate::engine::{self, card_from_row};
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn home(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let current = load_energy(&mut tx, user_id).await?;
    let now = Utc::now().timestamp();
    let refreshed = engine::refreshed(current, now, &state.config);
    save_energy(&mut tx, user_id, refreshed).await?;
    let coins = super::balance(&mut tx, user_id, "coins").await?;
    let shards = super::balance(&mut tx, user_id, "shards").await?;
    let today = engine::today();
    let daily = sqlx::query(
        "SELECT dc.day, dc.artwork_id, a.title_ru, a.license, a.source_url, \
                a.year_start, a.year_end, a.rarity::text AS rarity, \
                ar.name_ru AS artist, g.slug AS genre_slug, g.name_ru AS genre_name, \
                src.museum_name AS museum, img.path \
         FROM daily_challenges dc \
         JOIN artworks a ON a.id = dc.artwork_id \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN sources src ON src.id = a.source_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images \
            WHERE artwork_id = a.id AND role IN ('large', 'medium', 'thumb') \
            ORDER BY CASE role WHEN 'large' THEN 1 WHEN 'medium' THEN 2 ELSE 3 END \
            LIMIT 1 \
         ) img ON true \
         WHERE dc.day = $1",
    )
    .bind(today)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let due: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM review_schedule WHERE user_id = $1 AND due_on <= $2",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let profile = sqlx::query("SELECT streak_count, streak_last_date FROM profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    let streak: i32 = profile.try_get("streak_count").map_err(db)?;
    let streak_last: Option<chrono::NaiveDate> = profile.try_get("streak_last_date").map_err(db)?;
    let claimed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM ledger WHERE user_id = $1 AND idempotency_key = $2)",
    )
    .bind(user_id)
    .bind(format!("daily:{user_id}:{today}:coins"))
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let answered: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT mode::text FROM question_log \
         WHERE user_id = $1 AND answered_at IS NOT NULL \
           AND (answered_at AT TIME ZONE 'UTC')::date = $2",
    )
    .bind(user_id)
    .bind(today)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let catalog_total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM artworks WHERE published AND NOT hidden",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let collector_rows = sqlx::query(
        "WITH visible AS ( \
            SELECT p.user_id, p.nickname \
            FROM profiles p \
            JOIN users u ON u.id = p.user_id \
            WHERE u.deleted_at IS NULL \
              AND ( \
                p.user_id = $1 \
                OR p.privacy = 'public' \
                OR ( \
                  p.privacy = 'friends' \
                  AND EXISTS ( \
                    SELECT 1 FROM friendships f \
                    WHERE f.status = 'accepted' \
                      AND ( \
                        (f.user_id = $1 AND f.friend_id = p.user_id) \
                        OR (f.user_id = p.user_id AND f.friend_id = $1) \
                      ) \
                  ) \
                ) \
              ) \
         ), stats AS ( \
            SELECT c.user_id, \
                   COUNT(*)::bigint AS owned, \
                   COUNT(*) FILTER (WHERE c.rarity = 'legendary')::bigint AS legendary \
            FROM cards c \
            GROUP BY c.user_id \
         ) \
         SELECT v.user_id, v.nickname, s.owned, s.legendary, cover.path AS image_path, topg.name_ru AS genre_name \
         FROM visible v \
         JOIN stats s ON s.user_id = v.user_id \
         LEFT JOIN LATERAL ( \
            SELECT img.path \
            FROM cards c \
            JOIN artworks a ON a.id = c.artwork_id \
            LEFT JOIN LATERAL ( \
                SELECT path FROM images \
                WHERE artwork_id = a.id AND role IN ('thumb', 'medium') \
                ORDER BY CASE role WHEN 'thumb' THEN 1 ELSE 2 END \
                LIMIT 1 \
            ) img ON true \
            WHERE c.user_id = v.user_id \
            ORDER BY CASE c.rarity \
                WHEN 'legendary' THEN 1 WHEN 'epic' THEN 2 WHEN 'rare' THEN 3 ELSE 4 \
            END, c.acquired_at DESC \
            LIMIT 1 \
         ) cover ON true \
         LEFT JOIN LATERAL ( \
            SELECT g.name_ru \
            FROM cards c \
            JOIN artworks a ON a.id = c.artwork_id \
            JOIN genres g ON g.id = a.genre_id \
            WHERE c.user_id = v.user_id \
            GROUP BY g.name_ru \
            ORDER BY COUNT(*) DESC, g.name_ru \
            LIMIT 1 \
         ) topg ON true \
         WHERE s.owned > 0 \
         ORDER BY s.legendary DESC, s.owned DESC, v.nickname \
         LIMIT 12",
    )
    .bind(user_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    let next_in = next_energy_seconds(
        refreshed.amount,
        refreshed.as_of,
        now,
        state.config.energy.max,
        state.config.energy.regen_seconds,
    );
    let yesterday = today.checked_sub_signed(Duration::days(1));
    let reward_days = if streak_last == Some(today) {
        streak.max(1)
    } else if yesterday.is_some() && streak_last == yesterday {
        streak.saturating_add(1).max(1)
    } else {
        1
    };
    let grant = engine::daily_painting_reward(reward_days.max(1) as u32, &state.config);
    let daily_steps_done = ["daily_genre", "daily_era", "daily_region"]
        .iter()
        .all(|mode| answered_mode(&answered, mode));
    let daily_json = match daily {
        Some(row) => {
            let path: Option<String> = row.try_get("path").map_err(db)?;
            let year_start: Option<i32> = row.try_get("year_start").map_err(db)?;
            let year_end: Option<i32> = row.try_get("year_end").map_err(db)?;
            json!({
                "day": row.try_get::<chrono::NaiveDate, _>("day").map_err(db)?,
                "artwork_id": row.try_get::<Uuid, _>("artwork_id").map_err(db)?,
                "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
                "license": row.try_get::<Option<String>, _>("license").map_err(db)?,
                "source_url": row.try_get::<Option<String>, _>("source_url").map_err(db)?,
                "image_url": path.map(|path| media_url(&path)),
                "artist": row.try_get::<Option<String>, _>("artist").map_err(db)?,
                "year": year_label(year_start, year_end),
                "genre_slug": row.try_get::<Option<String>, _>("genre_slug").map_err(db)?,
                "genre_name": row.try_get::<Option<String>, _>("genre_name").map_err(db)?,
                "museum": row.try_get::<Option<String>, _>("museum").map_err(db)?,
                "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
                "claimed": claimed,
                "answered": daily_steps_done,
                "streak": streak,
            })
        }
        None => Value::Null,
    };
    let mut collectors = Vec::new();
    for row in collector_rows {
        let path: Option<String> = row.try_get("image_path").map_err(db)?;
        collectors.push(json!({
            "user_id": row.try_get::<Uuid, _>("user_id").map_err(db)?,
            "nickname": row.try_get::<String, _>("nickname").map_err(db)?,
            "owned": row.try_get::<i64, _>("owned").map_err(db)?,
            "legendary": row.try_get::<i64, _>("legendary").map_err(db)?,
            "total": catalog_total,
            "image_url": path.map(|path| media_url(&path)),
            "genre_name": row.try_get::<Option<String>, _>("genre_name").map_err(db)?,
        }));
    }
    let quiz_min = state.config.coins.quiz_min;
    let quiz_max = state.config.coins.quiz_max;
    let mut tasks = Vec::new();
    for mode in ["daily_genre", "daily_era", "daily_region", "style", "older_younger", "odd_one_out"] {
        tasks.push(task_json(mode, mode, quiz_min, quiz_max, 0, answered_mode(&answered, mode), 1));
    }
    tasks.push(task_json(
        "bonus_author",
        "bonus_author",
        state.config.coins.author_bonus,
        state.config.coins.author_bonus,
        0,
        answered_mode(&answered, "bonus_author"),
        1,
    ));
    tasks.push(task_json(
        "bonus_title",
        "bonus_title",
        state.config.coins.title_bonus,
        state.config.coins.title_bonus,
        0,
        answered_mode(&answered, "bonus_title"),
        1,
    ));
    tasks.push(task_json("claim", "claim", grant.coins, grant.coins, grant.shards, claimed, 1));
    if due > 0 {
        tasks.push(task_json("review", "review", quiz_min, quiz_max, 0, false, due));
    }
    Ok(json!({
        "energy": {
            "amount": refreshed.amount,
            "max": state.config.energy.max,
            "next_in_seconds": next_in,
        },
        "coins": coins,
        "shards": shards,
        "daily_challenge": daily_json,
        "due_reviews": due,
        "streak_count": streak,
        "tasks": tasks,
        "collectors": collectors,
    }))
}

fn answered_mode(answered: &[String], mode: &str) -> bool {
    answered.iter().any(|item| item == mode)
}

fn task_json(id: &str, mode: &str, coins_min: u32, coins_max: u32, shards: u32, done: bool, count: i64) -> Value {
    json!({
        "id": id,
        "mode": mode,
        "coins_min": coins_min,
        "coins_max": coins_max,
        "shards": shards,
        "done": done,
        "count": count,
    })
}

fn next_energy_seconds(amount: u32, as_of: i64, now: i64, max: u32, regen: u32) -> i64 {
    if amount >= max {
        return 0;
    }
    let regen = i64::from(regen.max(1));
    let elapsed = (now - as_of).max(0);
    let into = elapsed % regen;
    if into == 0 { regen } else { regen - into }
}

pub async fn collection(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT g.id, g.slug, g.name_ru, \
            (SELECT COUNT(*) FROM artworks a WHERE a.genre_id = g.id AND a.published AND NOT a.hidden) AS total, \
            (SELECT CASE WHEN EXISTS (SELECT 1 FROM user_styles us WHERE us.user_id = $1 AND us.genre_id = g.id) \
              THEN (SELECT COUNT(*) FROM artworks a WHERE a.genre_id = g.id AND a.published AND NOT a.hidden) \
              ELSE (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
                    WHERE c.user_id = $1 AND a.genre_id = g.id AND c.count >= 1) END) AS opened, \
            (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
              WHERE c.user_id = $1 AND a.genre_id = g.id AND c.count >= 1) AS owned \
         FROM genres g ORDER BY g.sort_order, g.name_ru",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let genres = genre_counts(&rows)?;
    Ok(json!({"genres": genres}))
}

pub async fn catalog(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let players: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE deleted_at IS NULL")
        .fetch_one(&state.pool)
        .await
        .map_err(db)?;
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.title_en, a.year_start, a.year_end, a.rarity::text AS rarity, \
                a.depth_level, \
                ar.id AS artist_id, ar.name_ru AS artist, \
                g.id AS genre_id, g.slug AS genre_slug, g.name_ru AS genre_name, \
                img.path, c.id AS card_id, COALESCE(c.count, 0) AS count, \
                COALESCE(owners.owners, 0) AS owners, \
                (vis.artwork_id IS NOT NULL) AS unlocked, \
                hint.source_kind AS grant_source, hint.milestone AS grant_milestone, \
                hint.path_title, hint.section_title, hint.node_title \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN cards c ON c.artwork_id = a.id AND c.user_id = $1 \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role = 'thumb' LIMIT 1 \
         ) img ON true \
         LEFT JOIN ( \
            SELECT artwork_id, COUNT(*)::bigint AS owners FROM cards GROUP BY artwork_id \
         ) owners ON owners.artwork_id = a.id \
         LEFT JOIN LATERAL ( \
            SELECT artwork_id FROM visible_artworks($1) v WHERE v.artwork_id = a.id LIMIT 1 \
         ) vis ON true \
         LEFT JOIN LATERAL ( \
            SELECT g.source_kind, g.milestone, sp.title_ru AS path_title, \
                   s.title_ru AS section_title, n.title_ru AS node_title \
            FROM unlock_grants g \
            LEFT JOIN path_nodes n ON n.id = g.node_id \
            LEFT JOIN path_sections s ON s.id = n.section_id \
            LEFT JOIN style_paths sp ON sp.id = COALESCE(s.path_id, g.path_id) \
            WHERE g.artwork_id = a.id \
            LIMIT 1 \
         ) hint ON true \
         WHERE a.published AND NOT a.hidden \
         ORDER BY g.sort_order NULLS LAST, a.title_ru",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let player = super::access::load_player(&mut conn, user_id, &state.config).await?;
    let mut cards = Vec::with_capacity(rows.len());
    let mut styles = Vec::new();
    let mut seen_styles = std::collections::HashSet::new();
    for row in rows {
        let artwork_id: Uuid = row.try_get("id").map_err(db)?;
        let genre_slug: Option<String> = row.try_get("genre_slug").map_err(db)?;
        let genre_name: Option<String> = row.try_get("genre_name").map_err(db)?;
        if let (Some(slug), Some(name)) = (genre_slug.clone(), genre_name.clone()) {
            if seen_styles.insert(slug.clone()) {
                styles.push(json!({
                    "id": row.try_get::<Option<Uuid>, _>("genre_id").map_err(db)?,
                    "slug": slug,
                    "name_ru": name,
                }));
            }
        }
        let path: Option<String> = row.try_get("path").map_err(db)?;
        let owners: i64 = row.try_get("owners").map_err(db)?;
        let year_start: Option<i32> = row.try_get("year_start").map_err(db)?;
        let year_end: Option<i32> = row.try_get("year_end").map_err(db)?;
        let rarity: String = row.try_get("rarity").map_err(db)?;
        let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
        let access = super::access::tier_for(
            &player,
            &super::access::ArtRef {
                id: artwork_id,
                genre_id,
                genre_slug: genre_slug.clone(),
                rarity: rarity.clone(),
                depth_level: row.try_get("depth_level").map_err(db)?,
            },
            &state.config,
        );
        let mut card = json!({
            "id": artwork_id,
            "artwork_id": artwork_id,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "title_en": row.try_get::<Option<String>, _>("title_en").map_err(db)?,
            "artist": row.try_get::<Option<String>, _>("artist").map_err(db)?,
            "artist_id": row.try_get::<Option<Uuid>, _>("artist_id").map_err(db)?,
            "year": year_label(year_start, year_end),
            "image_url": path
                .map(|path| media_url(&path))
                .unwrap_or_else(|| media_url(&format!("images/{artwork_id}/thumb.jpg"))),
            "rarity": rarity,
            "genre_id": genre_id,
            "genre_slug": genre_slug,
            "genre_name": genre_name,
            "owned": row.try_get::<Option<Uuid>, _>("card_id").map_err(db)?.is_some(),
            "count": row.try_get::<i32, _>("count").map_err(db)?,
            "owners": owners,
            "owners_percent": owners_percent(owners, players),
            "access": access.json(),
            "unlock_hint": if access.is_teaser() {
                Value::Null
            } else {
                unlock_hint(
                    &row.try_get::<Option<String>, _>("grant_source").map_err(db)?,
                    &row.try_get::<Option<String>, _>("path_title").map_err(db)?,
                    &row.try_get::<Option<String>, _>("section_title").map_err(db)?,
                    &row.try_get::<Option<String>, _>("node_title").map_err(db)?,
                    row.try_get::<Option<i32>, _>("grant_milestone").map_err(db)?,
                )
            },
        });
        if access.is_teaser() {
            if let Some(object) = card.as_object_mut() {
                object.remove("year");
            }
        }
        cards.push(card);
    }
    Ok(json!({
        "players": players,
        "styles": styles,
        "cards": cards,
    }))
}

fn unlock_hint(
    source: &Option<String>,
    path: &Option<String>,
    section: &Option<String>,
    node: &Option<String>,
    milestone: Option<i32>,
) -> Value {
    let Some(source) = source.as_deref() else {
        return Value::Null;
    };
    let text = match source {
        "baseline" | "card" => return Value::Null,
        "path_final" => format!(
            "Откроется после прохождения пути «{}»",
            path.as_deref().unwrap_or("стиля")
        ),
        "milestone" => format!("Откроется после {} итоговых тестов", milestone.unwrap_or(3)),
        _ => format!(
            "Откроется: {} → {} → {}",
            path.as_deref().unwrap_or("Путь"),
            section.as_deref().unwrap_or("Раздел"),
            node.as_deref().unwrap_or("Точка")
        ),
    };
    json!(text)
}

fn owners_percent(owners: i64, players: i64) -> i64 {
    if players <= 0 || owners <= 0 {
        return 0;
    }
    let owners = owners.min(players);
    (owners * 100 + players / 2) / players
}

pub async fn by_genre(state: &AppState, user_id: Uuid, genre: &str) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT g.id, g.slug, g.name_ru, \
            (SELECT COUNT(*) FROM artworks a WHERE a.genre_id = g.id AND a.published AND NOT a.hidden) AS total, \
            (SELECT CASE WHEN EXISTS (SELECT 1 FROM user_styles us WHERE us.user_id = $1 AND us.genre_id = g.id) \
              THEN (SELECT COUNT(*) FROM artworks a WHERE a.genre_id = g.id AND a.published AND NOT a.hidden) \
              ELSE (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
                    WHERE c.user_id = $1 AND a.genre_id = g.id AND c.count >= 1) END) AS opened, \
            (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
              WHERE c.user_id = $1 AND a.genre_id = g.id AND c.count >= 1) AS owned \
         FROM genres g WHERE g.slug = $2 OR g.id::text = $2",
    )
    .bind(user_id)
    .bind(genre)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::NotFound);
    };
    let genre_id: Uuid = row.try_get("id").map_err(db)?;
    let summary = genre_counts(std::slice::from_ref(&row))?;
    let cards = sqlx::query(
        "SELECT c.id, c.artwork_id, c.count, c.rarity::text AS rarity, c.mastery::text AS mastery, \
                a.title_ru, a.year_start, a.year_end, a.depth_level, g.slug AS genre_slug, \
                ar.name_ru AS artist, img.path \
         FROM cards c \
         JOIN artworks a ON a.id = c.artwork_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role = 'thumb' LIMIT 1 \
         ) img ON true \
         WHERE c.user_id = $1 AND a.genre_id = $2 ORDER BY a.title_ru",
    )
    .bind(user_id)
    .bind(genre_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let player = super::access::load_player(&mut conn, user_id, &state.config).await?;
    let mut owned = Vec::new();
    let mut common_extras: u32 = 0;
    let mut rare_extras: u32 = 0;
    for card in cards {
        let artwork_id: Uuid = card.try_get("artwork_id").map_err(db)?;
        let year_start: Option<i32> = card.try_get("year_start").map_err(db)?;
        let year_end: Option<i32> = card.try_get("year_end").map_err(db)?;
        let artist: Option<String> = card.try_get("artist").map_err(db)?;
        let path: Option<String> = card.try_get("path").map_err(db)?;
        let count: i32 = card.try_get("count").map_err(db)?;
        let rarity: String = card.try_get("rarity").map_err(db)?;
        let extras = (count - 1).max(0);
        match rarity.as_str() {
            "common" => common_extras += extras as u32,
            "rare" => rare_extras += extras as u32,
            _ => {}
        }
        let parsed = engine::parse_rarity(&rarity);
        let access = super::access::tier_for(
            &player,
            &super::access::ArtRef {
                id: artwork_id,
                genre_id: Some(genre_id),
                genre_slug: card.try_get("genre_slug").map_err(db)?,
                rarity: rarity.clone(),
                depth_level: card.try_get("depth_level").map_err(db)?,
            },
            &state.config,
        );
        let image_url = path
            .map(|path| media_url(&path))
            .unwrap_or_else(|| media_url(&format!("images/{artwork_id}/thumb.jpg")));
        let mut item = json!({
            "id": card.try_get::<Uuid, _>("id").map_err(db)?,
            "artwork_id": artwork_id,
            "title_ru": card.try_get::<String, _>("title_ru").map_err(db)?,
            "count": count,
            "extras": extras,
            "dismantle_value": state.config.melt.dismantle_shards.get(parsed),
            "rarity": rarity,
            "mastery": card.try_get::<String, _>("mastery").map_err(db)?,
            "owned": true,
            "image_url": image_url,
            "artist": artist,
            "year": year_label(year_start, year_end),
            "access": access.json(),
        });
        strip_teaser(&mut item, &access);
        owned.push(item);
    }
    let unowned_rare = unowned_targets(&state.pool, genre_id, user_id, "rare").await?;
    let unowned_epic = unowned_targets(&state.pool, genre_id, user_id, "epic").await?;
    Ok(json!({
        "genre": summary.into_iter().next().unwrap_or(Value::Null),
        "cards": owned,
        "melt_ready": {
            "common": common_extras >= state.config.melt.recipes.common_extras && unowned_rare > 0,
            "rare": rare_extras >= state.config.melt.recipes.rare_extras && unowned_epic > 0,
        },
        "melt_recipe": {
            "common_extras": state.config.melt.recipes.common_extras,
            "rare_extras": state.config.melt.recipes.rare_extras,
        },
    }))
}

fn genre_counts(rows: &[sqlx::postgres::PgRow]) -> Result<Vec<Value>, ApiError> {
    let mut out = Vec::new();
    for row in rows {
        out.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "slug": row.try_get::<String, _>("slug").map_err(db)?,
            "name_ru": row.try_get::<String, _>("name_ru").map_err(db)?,
            "owned": row.try_get::<i64, _>("owned").map_err(db)?,
            "opened": row.try_get::<i64, _>("opened").map_err(db)?,
            "total": row.try_get::<i64, _>("total").map_err(db)?,
        }));
    }
    Ok(out)
}

pub async fn search(state: &AppState, viewer: Option<Uuid>, query: &str) -> Result<Value, ApiError> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(json!({"artworks": [], "artists": [], "genres": []}));
    }
    let q = q.chars().take(80).collect::<String>();
    let pattern = like_pattern(&q);
    let artworks = sqlx::query(
        "SELECT DISTINCT a.id, a.title_ru, a.title_en, a.license, a.source_url, a.year_start, \
                a.rarity::text AS rarity, a.depth_level, \
                ar.name_ru AS artist_ru, g.id AS genre_id, g.name_ru AS genre_ru, g.slug AS genre_slug \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN artwork_tags at ON at.artwork_id = a.id \
         LEFT JOIN tags t ON t.id = at.tag_id \
         WHERE a.published AND NOT a.hidden AND ( \
            a.title_ru ILIKE $1 ESCAPE '\\' OR COALESCE(a.title_en, '') ILIKE $1 ESCAPE '\\' \
            OR COALESCE(ar.name_ru, '') ILIKE $1 ESCAPE '\\' OR COALESCE(ar.name_en, '') ILIKE $1 ESCAPE '\\' \
            OR COALESCE(g.name_ru, '') ILIKE $1 ESCAPE '\\' OR COALESCE(g.slug, '') ILIKE $1 ESCAPE '\\' \
            OR COALESCE(t.name_ru, '') ILIKE $1 ESCAPE '\\' OR COALESCE(t.slug, '') ILIKE $1 ESCAPE '\\' \
            OR EXISTS (SELECT 1 FROM aliases al WHERE al.artwork_id = a.id AND al.text ILIKE $1 ESCAPE '\\') \
         ) \
         ORDER BY a.title_ru LIMIT 30",
    )
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let player = match viewer {
        Some(user_id) => super::access::load_player(&mut conn, user_id, &state.config).await?,
        None => super::access::PlayerAccess::anonymous(),
    };
    let mut artwork_json = Vec::new();
    for row in artworks {
        let artwork_id: Uuid = row.try_get("id").map_err(db)?;
        let genre_slug: Option<String> = row.try_get("genre_slug").map_err(db)?;
        let rarity: String = row.try_get("rarity").map_err(db)?;
        let access = super::access::tier_for(
            &player,
            &super::access::ArtRef {
                id: artwork_id,
                genre_id: row.try_get("genre_id").map_err(db)?,
                genre_slug: genre_slug.clone(),
                rarity: rarity.clone(),
                depth_level: row.try_get("depth_level").map_err(db)?,
            },
            &state.config,
        );
        let mut item = json!({
            "id": artwork_id,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "title_en": row.try_get::<Option<String>, _>("title_en").map_err(db)?,
            "license": row.try_get::<Option<String>, _>("license").map_err(db)?,
            "source_url": row.try_get::<Option<String>, _>("source_url").map_err(db)?,
            "year_start": row.try_get::<Option<i32>, _>("year_start").map_err(db)?,
            "artist": row.try_get::<Option<String>, _>("artist_ru").map_err(db)?,
            "genre": row.try_get::<Option<String>, _>("genre_ru").map_err(db)?,
            "genre_slug": genre_slug,
            "rarity": rarity,
            "access": access.json(),
        });
        strip_teaser(&mut item, &access);
        artwork_json.push(item);
    }
    let artists = sqlx::query(
        "SELECT id, name_ru, name_en FROM artists \
         WHERE name_ru ILIKE $1 ESCAPE '\\' OR COALESCE(name_en, '') ILIKE $1 ESCAPE '\\' \
         ORDER BY name_ru LIMIT 15",
    )
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut artist_json = Vec::new();
    for row in artists {
        artist_json.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "name_ru": row.try_get::<String, _>("name_ru").map_err(db)?,
            "name_en": row.try_get::<Option<String>, _>("name_en").map_err(db)?,
        }));
    }
    let genres = sqlx::query(
        "SELECT id, slug, name_ru FROM genres \
         WHERE name_ru ILIKE $1 ESCAPE '\\' OR slug ILIKE $1 ESCAPE '\\' ORDER BY sort_order LIMIT 15",
    )
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut genre_json = Vec::new();
    for row in genres {
        genre_json.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "slug": row.try_get::<String, _>("slug").map_err(db)?,
            "name_ru": row.try_get::<String, _>("name_ru").map_err(db)?,
        }));
    }
    Ok(json!({
        "artworks": artwork_json,
        "artists": artist_json,
        "genres": genre_json,
    }))
}

fn like_pattern(query: &str) -> String {
    let escaped = query.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{escaped}%")
}

pub async fn artwork(state: &AppState, viewer: Option<Uuid>, id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let row = sqlx::query(
        "SELECT a.id, a.title_ru, a.title_en, a.year_start, a.year_end, a.medium_ru, a.dimensions, \
                a.license, a.source_url, a.description_ru, a.fame_score, a.rarity::text AS rarity, \
                a.depth_level, \
                a.published, a.hidden, ar.id AS artist_id, ar.name_ru AS artist_ru, ar.name_en AS artist_en, \
                g.id AS genre_id, g.slug AS genre_slug, g.name_ru AS genre_ru, \
                s.museum_name, s.slug AS source_slug \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         JOIN sources s ON s.id = a.source_id \
         WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::NotFound);
    };
    let hidden: bool = row.try_get("hidden").map_err(db)?;
    let published: bool = row.try_get("published").map_err(db)?;
    if hidden || !published {
        return Err(ApiError::NotFound);
    }
    let images = image_json(&mut tx, id).await?;
    let tags = sqlx::query(
        "SELECT t.slug, t.kind, t.name_ru FROM tags t \
         JOIN artwork_tags at ON at.tag_id = t.id WHERE at.artwork_id = $1 ORDER BY t.name_ru",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await
    .map_err(db)?;
    let mut tag_json = Vec::new();
    for tag in tags {
        tag_json.push(json!({
            "slug": tag.try_get::<String, _>("slug").map_err(db)?,
            "kind": tag.try_get::<String, _>("kind").map_err(db)?,
            "name_ru": tag.try_get::<String, _>("name_ru").map_err(db)?,
        }));
    }
    let aliases = sqlx::query_scalar::<_, String>("SELECT text FROM aliases WHERE artwork_id = $1 ORDER BY text")
        .bind(id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db)?;
    let mut in_collection = false;
    if let Some(user_id) = viewer {
        let card = sqlx::query(
            "SELECT id, mastery::text AS mastery, correct_days, formats_mask, last_correct_on, \
                    next_review_on, read_encyclopedia \
             FROM cards WHERE user_id = $1 AND artwork_id = $2",
        )
        .bind(user_id)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
        if let Some(card) = card {
            in_collection = true;
            let card_id: Uuid = card.try_get("id").map_err(db)?;
            let mut mastered = card_from_row(
                &card.try_get::<String, _>("mastery").map_err(db)?,
                card.try_get("correct_days").map_err(db)?,
                card.try_get("formats_mask").map_err(db)?,
                card.try_get("last_correct_on").map_err(db)?,
                card.try_get("next_review_on").map_err(db)?,
                true,
            );
            mastered = engine::advance_mastery(
                mastered,
                heart_domain::MasteryEvent::ReadEncyclopedia,
                engine::today(),
                &state.config,
            );
            save_mastery(&mut tx, user_id, card_id, &mastered, &state.config, engine::today(), None).await?;
        }
    }
    let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
    let player = match viewer {
        Some(user_id) => super::access::load_player(&mut tx, user_id, &state.config).await?,
        None => super::access::PlayerAccess::anonymous(),
    };
    let access = super::access::tier_for(
        &player,
        &super::access::ArtRef {
            id,
            genre_id,
            genre_slug: row.try_get("genre_slug").map_err(db)?,
            rarity: row.try_get("rarity").map_err(db)?,
            depth_level: row.try_get("depth_level").map_err(db)?,
        },
        &state.config,
    );
    tx.commit().await.map_err(db)?;
    let artist_id: Option<Uuid> = row.try_get("artist_id").map_err(db)?;
    let mut images = images;
    if access.is_teaser() {
        images.retain(|image| {
            matches!(image.get("role").and_then(|value| value.as_str()), Some("thumb" | "medium"))
        });
    }
    let mut body = json!({
        "id": id,
        "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
        "title_en": row.try_get::<Option<String>, _>("title_en").map_err(db)?,
        "year_start": row.try_get::<Option<i32>, _>("year_start").map_err(db)?,
        "year_end": row.try_get::<Option<i32>, _>("year_end").map_err(db)?,
        "medium_ru": row.try_get::<Option<String>, _>("medium_ru").map_err(db)?,
        "dimensions": row.try_get::<Option<String>, _>("dimensions").map_err(db)?,
        "license": row.try_get::<Option<String>, _>("license").map_err(db)?,
        "source_url": row.try_get::<Option<String>, _>("source_url").map_err(db)?,
        "description_ru": row.try_get::<Option<String>, _>("description_ru").map_err(db)?,
        "fame_score": row.try_get::<i32, _>("fame_score").map_err(db)?,
        "rarity": row.try_get::<String, _>("rarity").map_err(db)?,
        "artist": artist_id.map(|artist| json!({
            "id": artist,
            "name_ru": row.try_get::<Option<String>, _>("artist_ru").ok().flatten(),
            "name_en": row.try_get::<Option<String>, _>("artist_en").ok().flatten(),
        })),
        "genre": genre_id.map(|genre| json!({
            "id": genre,
            "slug": row.try_get::<Option<String>, _>("genre_slug").ok().flatten(),
            "name_ru": row.try_get::<Option<String>, _>("genre_ru").ok().flatten(),
        })),
        "source": {
            "museum_name": row.try_get::<String, _>("museum_name").map_err(db)?,
            "slug": row.try_get::<String, _>("source_slug").map_err(db)?,
        },
        "tags": tag_json,
        "aliases": aliases,
        "images": images,
        "in_collection": in_collection,
        "access": access.json(),
    });
    if let Some(object) = body.as_object_mut() {
        if access.is_teaser() {
            for key in [
                "year_start",
                "year_end",
                "medium_ru",
                "dimensions",
                "description_ru",
                "fame_score",
                "tags",
                "aliases",
                "in_collection",
            ] {
                object.remove(key);
            }
        } else if !access.is_full() {
            for key in ["fame_score", "tags", "aliases"] {
                object.remove(key);
            }
        }
    }
    Ok(body)
}

async fn image_json(tx: &mut Tx<'_>, artwork_id: Uuid) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT role, path, width, height FROM images WHERE artwork_id = $1 ORDER BY role",
    )
    .bind(artwork_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut images = Vec::new();
    for row in rows {
        let path: String = row.try_get("path").map_err(db)?;
        images.push(json!({
            "role": row.try_get::<String, _>("role").map_err(db)?,
            "path": path,
            "url": media_url(&path),
            "width": row.try_get::<i32, _>("width").map_err(db)?,
            "height": row.try_get::<i32, _>("height").map_err(db)?,
        }));
    }
    Ok(images)
}

/// A compact artist reference for similar authors and favorites.
fn artist_card(row: &sqlx::postgres::PgRow) -> Result<Value, ApiError> {
    Ok(json!({
        "id": row.try_get::<Uuid, _>("id").map_err(db)?,
        "name_ru": row.try_get::<String, _>("name_ru").map_err(db)?,
        "wikidata_qid": row.try_get::<Option<String>, _>("wikidata_qid").map_err(db)?,
        "birth_year": row.try_get::<Option<i32>, _>("birth_year").map_err(db)?,
        "death_year": row.try_get::<Option<i32>, _>("death_year").map_err(db)?,
    }))
}

pub async fn artist(state: &AppState, viewer: Option<Uuid>, id: Uuid) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT id, name_ru, name_en, birth_year, death_year, bio_ru, wikidata_qid FROM artists WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let viewer_id = viewer.unwrap_or(Uuid::nil());
    let favorite: bool = if viewer.is_some() {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM favorite_artists WHERE user_id = $1 AND artist_id = $2)",
        )
        .bind(viewer_id)
        .bind(id)
        .fetch_one(&state.pool)
        .await
        .map_err(db)?
    } else {
        false
    };
    let genre_rows = sqlx::query(
        "SELECT DISTINCT g.id, g.slug, g.name_ru \
         FROM artworks a JOIN genres g ON g.id = a.genre_id \
         WHERE a.artist_id = $1 AND a.published AND NOT a.hidden \
         ORDER BY g.name_ru",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut genres = Vec::new();
    for genre in genre_rows {
        genres.push(json!({
            "id": genre.try_get::<Uuid, _>("id").map_err(db)?,
            "slug": genre.try_get::<String, _>("slug").map_err(db)?,
            "name_ru": genre.try_get::<String, _>("name_ru").map_err(db)?,
        }));
    }
    let works = sqlx::query(
        "SELECT a.id, a.title_ru, a.title_en, a.year_start, a.year_end, a.license, a.source_url, \
                a.fame_score, a.rarity::text AS rarity, a.depth_level, \
                g.id AS genre_id, g.slug AS genre_slug, g.name_ru AS genre_ru, \
                src.museum_name, img.path, img.role, \
                EXISTS(SELECT 1 FROM cards c WHERE c.artwork_id = a.id AND c.user_id = $2) AS in_collection, \
                (a.id IN (SELECT artwork_id FROM visible_artworks($2))) AS unlocked \
         FROM artworks a \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN sources src ON src.id = a.source_id \
         LEFT JOIN LATERAL ( \
            SELECT path, role FROM images WHERE artwork_id = a.id AND role IN ('medium', 'thumb', 'large') \
            ORDER BY CASE role WHEN 'medium' THEN 1 WHEN 'thumb' THEN 2 ELSE 3 END LIMIT 1 \
         ) img ON true \
         WHERE a.artist_id = $1 AND a.published AND NOT a.hidden \
         ORDER BY a.year_start NULLS LAST, a.title_ru",
    )
    .bind(id)
    .bind(viewer_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let player = match viewer {
        Some(user_id) => super::access::load_player(&mut conn, user_id, &state.config).await?,
        None => super::access::PlayerAccess::anonymous(),
    };
    let mut artworks = Vec::new();
    let mut museums = Vec::new();
    let mut owned: i64 = 0;
    let artist_name: String = row.try_get("name_ru").map_err(db)?;
    for work in works {
        let artwork_id: Uuid = work.try_get("id").map_err(db)?;
        let in_collection: bool = work.try_get("in_collection").map_err(db)?;
        if in_collection {
            owned += 1;
        }
        if let Some(museum) = work.try_get::<Option<String>, _>("museum_name").map_err(db)? {
            if !museum.is_empty() && !museums.contains(&museum) {
                museums.push(museum);
            }
        }
        let path: Option<String> = work.try_get("path").map_err(db)?;
        let year_start: Option<i32> = work.try_get("year_start").map_err(db)?;
        let year_end: Option<i32> = work.try_get("year_end").map_err(db)?;
        let genre_id: Option<Uuid> = work.try_get("genre_id").map_err(db)?;
        let genre_slug: Option<String> = work.try_get("genre_slug").map_err(db)?;
        let rarity: String = work.try_get("rarity").map_err(db)?;
        let role: Option<String> = work.try_get("role").map_err(db)?;
        let access = super::access::tier_for(
            &player,
            &super::access::ArtRef {
                id: artwork_id,
                genre_id,
                genre_slug: genre_slug.clone(),
                rarity: rarity.clone(),
                depth_level: work.try_get("depth_level").map_err(db)?,
            },
            &state.config,
        );
        let image_url = if access.is_teaser() && role.as_deref() == Some("large") {
            None
        } else {
            path.map(|path| media_url(&path))
        };
        let mut item = json!({
            "id": artwork_id,
            "title_ru": work.try_get::<String, _>("title_ru").map_err(db)?,
            "title_en": work.try_get::<Option<String>, _>("title_en").map_err(db)?,
            "year_start": year_start,
            "year_end": year_end,
            "year": year_label(year_start, year_end),
            "license": work.try_get::<Option<String>, _>("license").map_err(db)?,
            "source_url": work.try_get::<Option<String>, _>("source_url").map_err(db)?,
            "fame_score": work.try_get::<i32, _>("fame_score").map_err(db)?,
            "rarity": rarity,
            "image_url": image_url,
            "in_collection": in_collection,
            "access": access.json(),
            "artist": { "id": id, "name_ru": artist_name.clone() },
            "genre": genre_id.map(|genre| json!({
                "id": genre,
                "slug": genre_slug,
                "name_ru": work.try_get::<Option<String>, _>("genre_ru").ok().flatten(),
            })),
            "source": { "museum_name": work.try_get::<Option<String>, _>("museum_name").ok().flatten() },
        });
        strip_teaser(&mut item, &access);
        artworks.push(item);
    }
    let similar_rows = sqlx::query(
        "SELECT ar.id, ar.name_ru, ar.wikidata_qid, ar.birth_year, ar.death_year, \
                COUNT(DISTINCT a.genre_id) AS shared \
         FROM artists ar \
         JOIN artworks a ON a.artist_id = ar.id AND a.published AND NOT a.hidden AND a.genre_id IS NOT NULL \
         WHERE ar.id <> $1 \
           AND a.genre_id IN ( \
             SELECT DISTINCT genre_id FROM artworks \
             WHERE artist_id = $1 AND published AND NOT hidden AND genre_id IS NOT NULL \
           ) \
         GROUP BY ar.id \
         ORDER BY shared DESC, ar.name_ru \
         LIMIT 8",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut similar = Vec::new();
    for person in &similar_rows {
        similar.push(artist_card(person)?);
    }
    if similar.is_empty() {
        if let Some(birth) = row.try_get::<Option<i32>, _>("birth_year").map_err(db)? {
            let peers = sqlx::query(
                "SELECT id, name_ru, wikidata_qid, birth_year, death_year FROM artists \
                 WHERE id <> $1 AND birth_year BETWEEN $2 AND $3 \
                   AND EXISTS ( \
                     SELECT 1 FROM artworks a WHERE a.artist_id = artists.id AND a.published AND NOT a.hidden \
                   ) \
                 ORDER BY abs(birth_year - $4), name_ru \
                 LIMIT 6",
            )
            .bind(id)
            .bind(birth.saturating_sub(25))
            .bind(birth.saturating_add(25))
            .bind(birth)
            .fetch_all(&state.pool)
            .await
            .map_err(db)?;
            for person in &peers {
                similar.push(artist_card(person)?);
            }
        }
    }
    let opened = artworks.len() as i64;
    Ok(json!({
        "id": id,
        "name_ru": artist_name,
        "name_en": row.try_get::<Option<String>, _>("name_en").map_err(db)?,
        "birth_year": row.try_get::<Option<i32>, _>("birth_year").map_err(db)?,
        "death_year": row.try_get::<Option<i32>, _>("death_year").map_err(db)?,
        "bio_ru": row.try_get::<Option<String>, _>("bio_ru").map_err(db)?,
        "wikidata_qid": row.try_get::<Option<String>, _>("wikidata_qid").map_err(db)?,
        "favorite": favorite,
        "owned": owned,
        "opened": opened,
        "genres": genres,
        "museums": museums,
        "artworks": artworks,
        "similar": similar,
        "related": similar,
    }))
}

pub async fn artists_by_qid(state: &AppState, qids: &[String]) -> Result<Value, ApiError> {
    if qids.is_empty() {
        return Ok(json!({ "artists": [] }));
    }
    let rows = sqlx::query(
        "SELECT id, name_ru, wikidata_qid, birth_year, death_year FROM artists WHERE wikidata_qid = ANY($1)",
    )
    .bind(qids)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut artists = Vec::new();
    for row in &rows {
        artists.push(artist_card(row)?);
    }
    Ok(json!({ "artists": artists }))
}

pub async fn set_favorite_artist(
    state: &AppState,
    user_id: Uuid,
    artist_id: Uuid,
    favorite: bool,
) -> Result<Value, ApiError> {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM artists WHERE id = $1)")
        .bind(artist_id)
        .fetch_one(&state.pool)
        .await
        .map_err(db)?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    if favorite {
        sqlx::query(
            "INSERT INTO favorite_artists (user_id, artist_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        )
        .bind(user_id)
        .bind(artist_id)
        .execute(&state.pool)
        .await
        .map_err(db)?;
    } else {
        sqlx::query("DELETE FROM favorite_artists WHERE user_id = $1 AND artist_id = $2")
            .bind(user_id)
            .bind(artist_id)
            .execute(&state.pool)
            .await
            .map_err(db)?;
    }
    Ok(json!({ "artist_id": artist_id, "favorite": favorite }))
}

pub async fn favorite_artists(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT ar.id, ar.name_ru, ar.wikidata_qid, ar.birth_year, ar.death_year \
         FROM favorite_artists f \
         JOIN artists ar ON ar.id = f.artist_id \
         WHERE f.user_id = $1 \
         ORDER BY f.created_at DESC, ar.name_ru",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut artists = Vec::new();
    for row in &rows {
        artists.push(artist_card(row)?);
    }
    Ok(json!({ "artists": artists }))
}

pub async fn genre(state: &AppState, viewer: Option<Uuid>, id: &str) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT id, slug, name_ru, description_ru, era_ru, visual_traits FROM genres \
         WHERE slug = $1 OR id::text = $1",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let genre_id: Uuid = row.try_get("id").map_err(db)?;
    let user = viewer.unwrap_or(Uuid::nil());
    let owned: i64 = if viewer.is_some() {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
             WHERE c.user_id = $1 AND a.genre_id = $2",
        )
        .bind(user)
        .bind(genre_id)
        .fetch_one(&state.pool)
        .await
        .map_err(db)?
    } else {
        0
    };
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM artworks WHERE genre_id = $1 AND published AND NOT hidden",
    )
    .bind(genre_id)
    .fetch_one(&state.pool)
    .await
    .map_err(db)?;
    let opened: i64 = if viewer.is_some() {
        sqlx::query_scalar(
            "SELECT CASE WHEN EXISTS (SELECT 1 FROM user_styles WHERE user_id = $1 AND genre_id = $2) \
             THEN $3 ELSE (SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
                           WHERE c.user_id = $1 AND a.genre_id = $2 AND c.count >= 1) END",
        )
        .bind(user)
        .bind(genre_id)
        .bind(total)
        .fetch_one(&state.pool)
        .await
        .map_err(db)?
    } else {
        0
    };
    let slug: String = row.try_get("slug").map_err(db)?;
    let works = sqlx::query(
        "SELECT a.id, a.title_ru, a.license, a.source_url, a.rarity::text AS rarity, a.depth_level, \
                ar.name_ru AS artist \
         FROM artworks a LEFT JOIN artists ar ON ar.id = a.artist_id \
         WHERE a.genre_id = $1 AND a.published AND NOT a.hidden \
         ORDER BY a.title_ru LIMIT 60",
    )
    .bind(genre_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let player = match viewer {
        Some(user_id) => super::access::load_player(&mut conn, user_id, &state.config).await?,
        None => super::access::PlayerAccess::anonymous(),
    };
    let mut artworks = Vec::new();
    for work in works {
        let artwork_id: Uuid = work.try_get("id").map_err(db)?;
        let rarity: String = work.try_get("rarity").map_err(db)?;
        let access = super::access::tier_for(
            &player,
            &super::access::ArtRef {
                id: artwork_id,
                genre_id: Some(genre_id),
                genre_slug: Some(slug.clone()),
                rarity: rarity.clone(),
                depth_level: work.try_get("depth_level").map_err(db)?,
            },
            &state.config,
        );
        artworks.push(json!({
            "id": artwork_id,
            "title_ru": work.try_get::<String, _>("title_ru").map_err(db)?,
            "license": work.try_get::<Option<String>, _>("license").map_err(db)?,
            "source_url": work.try_get::<Option<String>, _>("source_url").map_err(db)?,
            "artist": work.try_get::<Option<String>, _>("artist").map_err(db)?,
            "rarity": rarity,
            "access": access.json(),
        }));
    }
    Ok(json!({
        "id": genre_id,
        "slug": slug,
        "name_ru": row.try_get::<String, _>("name_ru").map_err(db)?,
        "description_ru": row.try_get::<Option<String>, _>("description_ru").map_err(db)?,
        "era_ru": row.try_get::<Option<String>, _>("era_ru").map_err(db)?,
        "visual_traits": row.try_get::<Option<Value>, _>("visual_traits").map_err(db)?,
        "owned": owned,
        "opened": opened,
        "total": total,
        "artworks": artworks,
    }))
}

pub async fn museum(state: &AppState, viewer: Option<Uuid>, user_id: Uuid) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT p.nickname, p.privacy::text AS privacy FROM profiles p \
         JOIN users u ON u.id = p.user_id WHERE p.user_id = $1 AND u.deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let privacy: String = row.try_get("privacy").map_err(db)?;
    let allowed = if viewer == Some(user_id) {
        true
    } else if privacy == "public" {
        true
    } else if privacy == "private" {
        false
    } else if let Some(viewer) = viewer {
        let friends: bool = sqlx::query_scalar(
            "SELECT EXISTS( \
                SELECT 1 FROM friendships WHERE status = 'accepted' AND ( \
                    (user_id = $1 AND friend_id = $2) OR (user_id = $2 AND friend_id = $1) \
                ))",
        )
        .bind(viewer)
        .bind(user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(db)?;
        friends
    } else {
        false
    };
    if !allowed {
        return Err(ApiError::Forbidden);
    }
    let titles: Vec<String> = sqlx::query_scalar(
        "SELECT title FROM profile_titles WHERE user_id = $1 ORDER BY title",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let slots = sqlx::query(
        "SELECT m.slot, m.card_id, c.artwork_id, c.rarity::text AS rarity, c.mastery::text AS mastery, a.title_ru \
         FROM museum_slots m \
         LEFT JOIN cards c ON c.id = m.card_id \
         LEFT JOIN artworks a ON a.id = c.artwork_id \
         WHERE m.user_id = $1 ORDER BY m.slot",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut slot_json = Vec::new();
    for slot in slots {
        slot_json.push(json!({
            "slot": slot.try_get::<i32, _>("slot").map_err(db)?,
            "card_id": slot.try_get::<Option<Uuid>, _>("card_id").map_err(db)?,
            "artwork_id": slot.try_get::<Option<Uuid>, _>("artwork_id").map_err(db)?,
            "title_ru": slot.try_get::<Option<String>, _>("title_ru").map_err(db)?,
            "rarity": slot.try_get::<Option<String>, _>("rarity").map_err(db)?,
            "mastery": slot.try_get::<Option<String>, _>("mastery").map_err(db)?,
        }));
    }
    let styles = super::styles::profile_styles(state, user_id).await?;
    Ok(json!({
        "user_id": user_id,
        "nickname": row.try_get::<String, _>("nickname").map_err(db)?,
        "privacy": privacy,
        "titles": titles,
        "slots": slot_json,
        "styles": styles,
    }))
}

pub async fn trails(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(
        "SELECT t.slug, t.title_ru, t.summary_ru, p.day_index, p.quiz_passed \
         FROM trails t \
         LEFT JOIN trail_progress p ON p.trail_id = t.id AND p.user_id = $1 \
         ORDER BY t.title_ru",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut list = Vec::new();
    for row in rows {
        list.push(json!({
            "slug": row.try_get::<String, _>("slug").map_err(db)?,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "summary_ru": row.try_get::<String, _>("summary_ru").map_err(db)?,
            "day_index": row.try_get::<Option<i32>, _>("day_index").map_err(db)?.unwrap_or(0),
            "quiz_passed": row.try_get::<Option<bool>, _>("quiz_passed").map_err(db)?.unwrap_or(false),
        }));
    }
    Ok(json!({"trails": list}))
}

pub async fn trail(state: &AppState, user_id: Uuid, slug: &str) -> Result<Value, ApiError> {
    let row = sqlx::query("SELECT id, slug, title_ru, summary_ru FROM trails WHERE slug = $1")
        .bind(slug)
        .fetch_optional(&state.pool)
        .await
        .map_err(db)?
        .ok_or(ApiError::NotFound)?;
    let trail_id: Uuid = row.try_get("id").map_err(db)?;
    let days = sqlx::query(
        "SELECT day_index, lesson_ru, artwork_ids FROM trail_days WHERE trail_id = $1 ORDER BY day_index",
    )
    .bind(trail_id)
    .fetch_all(&state.pool)
    .await
    .map_err(db)?;
    let mut day_json = Vec::new();
    for day in days {
        day_json.push(json!({
            "day_index": day.try_get::<i32, _>("day_index").map_err(db)?,
            "lesson_ru": day.try_get::<String, _>("lesson_ru").map_err(db)?,
            "artwork_ids": day.try_get::<Vec<Uuid>, _>("artwork_ids").map_err(db)?,
        }));
    }
    let progress = sqlx::query(
        "SELECT day_index, quiz_passed FROM trail_progress WHERE user_id = $1 AND trail_id = $2",
    )
    .bind(user_id)
    .bind(trail_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    let (day_index, quiz_passed) = match progress {
        Some(progress) => (
            progress.try_get::<i32, _>("day_index").map_err(db)?,
            progress.try_get::<bool, _>("quiz_passed").map_err(db)?,
        ),
        None => (0, false),
    };
    Ok(json!({
        "slug": row.try_get::<String, _>("slug").map_err(db)?,
        "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
        "summary_ru": row.try_get::<String, _>("summary_ru").map_err(db)?,
        "progress": {"day_index": day_index, "quiz_passed": quiz_passed},
        "days": day_json,
    }))
}

fn strip_teaser(item: &mut Value, access: &super::access::Resolved) {
    if !access.is_teaser() {
        return;
    }
    if let Some(object) = item.as_object_mut() {
        for key in ["year", "year_start", "year_end", "fame_score", "description_ru"] {
            object.remove(key);
        }
    }
}

async fn unowned_targets(
    pool: &sqlx::PgPool,
    genre_id: Uuid,
    user_id: Uuid,
    rarity: &str,
) -> Result<i64, ApiError> {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM artworks a \
         WHERE a.genre_id = $1 AND a.rarity = $2::rarity AND a.published AND NOT a.hidden \
           AND NOT EXISTS ( \
             SELECT 1 FROM cards c WHERE c.user_id = $3 AND c.artwork_id = a.id AND c.count >= 1 \
           )",
    )
    .bind(genre_id)
    .bind(rarity)
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(db)
}

pub async fn _profile_touch(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let profile = profile_json(&mut tx, user_id).await?;
    tx.commit().await.map_err(db)?;
    Ok(profile)
}
