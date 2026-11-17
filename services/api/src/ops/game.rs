//! Rewards, packs, and answers. Rolls and mastery go through `heart-domain`.

use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate, Utc};
use heart_domain::museum::{precise_eye_available, second_chance_available, BonusUsage, ShowcaseSlot};
use heart_domain::questions::{
    build_daily, build_odd_one_out, build_older_younger, build_style_question, DailySource, DatedArt, TaggedArt,
};
use heart_domain::{AnswerFormat, AnswerVerdict, DomainError, HuntTarget, MasteryEvent, PackKind, PityState, PoolCard};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::{
    balance, ensure_shell, load_energy, lock_user, media_url, post_ledger, save_energy, save_mastery, track, year_label,
    Tx,
};
use crate::engine::{self, card_from_row};
use crate::error::{db, ApiError};
use crate::state::AppState;

pub async fn odds(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let pity = pity_of(&mut tx, user_id).await?;
    tx.commit().await.map_err(db)?;
    let cfg = &state.config;
    Ok(json!({
        "version": cfg.version,
        "odds": {"common": cfg.odds.common, "rare": cfg.odds.rare, "epic": cfg.odds.epic, "legendary": cfg.odds.legendary},
        "pity": {"epic_every": cfg.pity.epic_every, "legend_every": cfg.pity.legend_every},
        "hunt_weight": cfg.hunt.weight,
        "hunt_pity": {
            "common": cfg.hunt_pity_packs(heart_domain::Rarity::Common),
            "rare": cfg.hunt_pity_packs(heart_domain::Rarity::Rare),
            "epic": cfg.hunt_pity_packs(heart_domain::Rarity::Epic),
            "legendary": cfg.hunt_pity_packs(heart_domain::Rarity::Legendary),
        },
        "player": {"packs_since_epic": pity.packs_since_epic, "packs_since_legend": pity.packs_since_legend},
        "packs": {
            "genre_cost": cfg.packs.genre_cost,
            "genre_size": cfg.packs.genre_size,
            "shard_cost": PACK_SHARD_COST,
        },
    }))
}

const PACK_SHARD_COST: u32 = 40;

pub async fn open_pack(
    state: &AppState,
    user_id: Uuid,
    genre_slug: Option<&str>,
    artist_id: Option<Uuid>,
    pay_shards: bool,
    idem: Option<String>,
) -> Result<Value, ApiError> {
    let genre_slug = genre_slug.map(str::trim).filter(|slug| !slug.is_empty());
    if genre_slug.is_some() == artist_id.is_some() {
        return Err(ApiError::bad("genre_slug or artist_id is required"));
    }
    let key = idem.unwrap_or_else(|| format!("pack:{user_id}:{}", Uuid::new_v4()));
    let stored_key = format!("pack:{user_id}:{key}");
    let mut tx = state.pool.begin().await.map_err(db)?;
    let result = open_in_tx(
        &mut tx,
        state,
        user_id,
        &PackKind::Genre,
        genre_slug,
        &stored_key,
        artist_id,
        pay_shards,
    )
    .await?;
    tx.commit().await.map_err(db)?;
    Ok(result)
}

pub async fn claim_daily(state: &AppState, user_id: Uuid, genre_slug: Option<&str>) -> Result<Value, ApiError> {
    let today = engine::today();
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let row = sqlx::query("SELECT streak_count, streak_last_date FROM profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    let streak_count: i32 = row.try_get("streak_count").map_err(db)?;
    let last: Option<NaiveDate> = row.try_get("streak_last_date").map_err(db)?;
    if last == Some(today) {
        let gift = load_opening(&mut tx, &format!("daily-gift:{user_id}:{today}")).await?;
        let reward = engine::daily_painting_reward(streak_count.max(1) as u32, &state.config);
        tx.commit().await.map_err(db)?;
        return Ok(json!({
            "replayed": true,
            "coins": reward.coins,
            "shards": reward.shards,
            "streak": streak_count,
            "streak_bonus": reward.streak_bonus,
            "gift": gift,
        }));
    }
    let yesterday = today.checked_sub_signed(Duration::days(1));
    let streak = if last.is_some() && last == yesterday { streak_count + 1 } else { 1 };
    let reward = engine::daily_painting_reward(streak.max(1) as u32, &state.config);
    post_ledger(
        &mut tx,
        user_id,
        "coins",
        i64::from(reward.coins),
        "daily",
        &format!("daily:{user_id}:{today}:coins"),
        json!({"streak": streak}),
    )
    .await?;
    post_ledger(
        &mut tx,
        user_id,
        "shards",
        i64::from(reward.shards),
        "daily",
        &format!("daily:{user_id}:{today}:shards"),
        json!({"streak": streak}),
    )
    .await?;
    sqlx::query("UPDATE profiles SET streak_count = $2, streak_last_date = $3 WHERE user_id = $1")
        .bind(user_id)
        .bind(streak)
        .bind(today)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    let gift = match open_in_tx(
        &mut tx,
        state,
        user_id,
        &PackKind::DailyGift,
        genre_slug,
        &format!("daily-gift:{user_id}:{today}"),
        None,
        false,
    )
    .await
    {
        Ok(value) => value,
        Err(ApiError::Conflict(body)) if body.get("error").and_then(|v| v.as_str()) == Some("no_content") => {
            Value::Null
        }
        Err(err) => return Err(err),
    };
    tx.commit().await.map_err(db)?;
    Ok(json!({
        "replayed": false,
        "coins": reward.coins,
        "shards": reward.shards,
        "streak": streak,
        "streak_bonus": reward.streak_bonus,
        "gift": gift,
    }))
}

pub(crate) async fn open_trail(
    state: &AppState,
    user_id: Uuid,
    guaranteed: Uuid,
    idem: &str,
) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let result = open_in_tx(
        &mut tx,
        state,
        user_id,
        &PackKind::Trail {
            guaranteed_card_id: guaranteed.to_string(),
        },
        None,
        idem,
        None,
        false,
    )
    .await?;
    tx.commit().await.map_err(db)?;
    Ok(result)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn open_in_tx(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    kind: &PackKind,
    genre: Option<&str>,
    key: &str,
    artist_id: Option<Uuid>,
    pay_shards: bool,
) -> Result<Value, ApiError> {
    if let Some(existing) = load_opening(tx, key).await? {
        let mut body = existing;
        if let Some(object) = body.as_object_mut() {
            object.insert("replayed".into(), json!(true));
        }
        return Ok(body);
    }
    lock_user(tx, user_id).await?;
    ensure_shell(tx, user_id, state.config.energy.max as i32).await?;
    let genre_id = match genre {
        Some(slug) => {
            let id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM genres WHERE slug = $1")
                .bind(slug)
                .fetch_optional(&mut **tx)
                .await
                .map_err(db)?;
            if id.is_none() && matches!(kind, PackKind::Genre) {
                return Err(ApiError::NotFound);
            }
            id
        }
        None => None,
    };
    let mut pool = load_pool(tx).await?;
    let artist_genre = if let Some(artist_id) = artist_id {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id::text FROM artworks WHERE artist_id = $1 AND published AND NOT hidden",
        )
        .bind(artist_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
        if ids.is_empty() {
            return Err(ApiError::NotFound);
        }
        let allowed: HashSet<String> = ids.into_iter().collect();
        let stamp = format!("artist:{artist_id}");
        pool.retain(|card| allowed.contains(&card.id));
        for card in &mut pool {
            card.genre = stamp.clone();
        }
        Some(stamp)
    } else {
        None
    };
    let filter_owned = artist_genre.clone().or_else(|| genre.map(str::to_string));
    let filter = filter_owned.as_deref();
    if pool.is_empty() || (filter.is_some() && !pool.iter().any(|card| Some(card.genre.as_str()) == filter)) {
        return Err(ApiError::Conflict(json!({"error": "no_content", "message": "no published artworks"})));
    }
    let cost = match kind {
        PackKind::Genre | PackKind::Onboarding => state.config.packs.genre_cost,
        PackKind::DailyGift | PackKind::Trail { .. } => 0,
    };
    let shard_cost = if pay_shards && matches!(kind, PackKind::Genre | PackKind::Onboarding) {
        PACK_SHARD_COST
    } else {
        0
    };
    if shard_cost > 0 {
        let shards = balance(tx, user_id, "shards").await?;
        if shards < i64::from(shard_cost) {
            return Err(ApiError::Conflict(json!({
                "error": "insufficient_shards",
                "balance": shards,
                "cost": shard_cost,
            })));
        }
    } else if cost > 0 {
        let coins = balance(tx, user_id, "coins").await?;
        if coins < i64::from(cost) {
            return Err(ApiError::Conflict(json!({
                "error": "insufficient_coins",
                "balance": coins,
                "cost": cost,
            })));
        }
    }
    let owned_rows: Vec<String> = sqlx::query_scalar("SELECT artwork_id::text FROM cards WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    let owned: HashSet<String> = owned_rows.into_iter().collect();
    let pity_before = pity_of(tx, user_id).await?;
    let hunt_rows = sqlx::query(
        "SELECT artwork_id::text AS artwork_id, progress FROM hunts WHERE user_id = $1 AND active",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let pool_ids: HashSet<&str> = pool.iter().map(|card| card.id.as_str()).collect();
    let mut hunts = Vec::new();
    for row in hunt_rows {
        let artwork_id: String = row.try_get("artwork_id").map_err(db)?;
        let progress: i32 = row.try_get("progress").map_err(db)?;
        if pool_ids.contains(artwork_id.as_str()) {
            hunts.push(HuntTarget {
                card_id: artwork_id,
                progress: progress.max(0) as u32,
            });
        }
    }
    let mut rng = engine::fresh_rng();
    let opened = engine::open_with_rng(&pool, &owned, pity_before, &hunts, filter, &state.config, kind, &mut rng)
        .map_err(pack_err)?;
    if opened.cards.is_empty() {
        return Err(ApiError::Conflict(json!({"error": "no_content", "message": "empty pack"})));
    }
    let mut cards = Vec::new();
    for (index, drawn) in opened.cards.iter().enumerate() {
        let card = grant_drawn(tx, state, user_id, drawn, &format!("{key}:shards:{index}")).await?;
        cards.push(card);
    }
    let charged = if shard_cost > 0 {
        post_ledger(
            tx,
            user_id,
            "shards",
            -i64::from(shard_cost),
            "pack",
            &format!("{key}:shards-cost"),
            json!({"genre": genre, "artist_id": artist_id}),
        )
        .await?;
        shard_cost
    } else if opened.coin_cost > 0 {
        post_ledger(
            tx,
            user_id,
            "coins",
            -i64::from(opened.coin_cost),
            "pack",
            &format!("{key}:coins"),
            json!({"genre": genre, "artist_id": artist_id}),
        )
        .await?;
        opened.coin_cost
    } else {
        0
    };
    sqlx::query(
        "UPDATE pity_counters SET packs_since_epic = $2, packs_since_legend = $3 WHERE user_id = $1",
    )
    .bind(user_id)
    .bind(opened.pity.packs_since_epic as i32)
    .bind(opened.pity.packs_since_legend as i32)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    for report in &opened.hunt_reports {
        if !report.applies {
            continue;
        }
        let Ok(artwork_id) = Uuid::parse_str(&report.card_id) else { continue };
        if report.completed {
            sqlx::query("UPDATE hunts SET active = false, progress = 0 WHERE user_id = $1 AND artwork_id = $2 AND active")
                .bind(user_id)
                .bind(artwork_id)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
        } else {
            sqlx::query("UPDATE hunts SET progress = $3 WHERE user_id = $1 AND artwork_id = $2 AND active")
                .bind(user_id)
                .bind(artwork_id)
                .bind(report.progress as i32)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
        }
    }
    let coins_left = balance(tx, user_id, "coins").await?;
    let shards_left = balance(tx, user_id, "shards").await?;
    let body = json!({
        "replayed": false,
        "cost": charged,
        "currency": if shard_cost > 0 { "shards" } else { "coins" },
        "coins": coins_left,
        "shards": shards_left,
        "pity": {"packs_since_epic": opened.pity.packs_since_epic, "packs_since_legend": opened.pity.packs_since_legend},
        "pity_before": {"packs_since_epic": pity_before.packs_since_epic, "packs_since_legend": pity_before.packs_since_legend},
        "cards": cards,
        "hunts": opened.hunt_reports.iter().map(|report| json!({
            "artwork_id": report.card_id,
            "chance_percent": report.chance_percent,
            "progress": report.progress,
            "completed": report.completed,
            "applies": report.applies,
        })).collect::<Vec<_>>(),
    });
    let inserted = sqlx::query(
        "INSERT INTO pack_openings (user_id, pack_type, genre_id, cost, odds_version, pity_before, result, idempotency_key) \
         VALUES ($1, $2::pack_type, $3, $4, $5, $6, $7, $8) ON CONFLICT (idempotency_key) DO NOTHING",
    )
    .bind(user_id)
    .bind(pack_type_name(kind))
    .bind(genre_id)
    .bind(charged as i32)
    .bind(state.config.version as i32)
    .bind(json!({"packs_since_epic": pity_before.packs_since_epic, "packs_since_legend": pity_before.packs_since_legend}))
    .bind(&body)
    .bind(key)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if inserted.rows_affected() == 0 {
        return Err(ApiError::Conflict(json!({"error": "conflict", "message": "pack already opened"})));
    }
    track(tx, user_id, "pack_open", json!({"pack": pack_type_name(kind), "cards": opened.cards.len()})).await?;
    Ok(body)
}

fn pack_type_name(kind: &PackKind) -> &'static str {
    match kind {
        PackKind::Genre | PackKind::Onboarding => "genre",
        PackKind::DailyGift => "daily_gift",
        PackKind::Trail { .. } => "trail",
    }
}

fn pack_err(err: DomainError) -> ApiError {
    match err {
        DomainError::EmptyPool | DomainError::EmptyGenre(_) => {
            ApiError::Conflict(json!({"error": "no_content", "message": err.to_string()}))
        }
        DomainError::GenreRequired => ApiError::bad("genre_slug is required"),
        other => ApiError::Conflict(json!({"error": "pack_failed", "message": other.to_string()})),
    }
}

async fn load_opening(tx: &mut Tx<'_>, key: &str) -> Result<Option<Value>, ApiError> {
    let value: Option<Value> = sqlx::query_scalar("SELECT result FROM pack_openings WHERE idempotency_key = $1")
        .bind(key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db)?;
    Ok(value)
}

async fn pity_of(tx: &mut Tx<'_>, user_id: Uuid) -> Result<PityState, ApiError> {
    let row = sqlx::query("SELECT packs_since_epic, packs_since_legend FROM pity_counters WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let epic: i32 = row.try_get("packs_since_epic").map_err(db)?;
    let legend: i32 = row.try_get("packs_since_legend").map_err(db)?;
    Ok(PityState {
        packs_since_epic: epic.max(0) as u32,
        packs_since_legend: legend.max(0) as u32,
    })
}

async fn load_pool(tx: &mut Tx<'_>) -> Result<Vec<PoolCard>, ApiError> {
    let rows = sqlx::query(
        "SELECT a.id::text AS id, COALESCE(g.slug, '') AS genre, a.rarity::text AS rarity \
         FROM artworks a LEFT JOIN genres g ON g.id = a.genre_id \
         WHERE a.published AND NOT a.hidden",
    )
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut pool = Vec::new();
    for row in rows {
        pool.push(PoolCard::new(
            row.try_get::<String, _>("id").map_err(db)?,
            row.try_get::<String, _>("genre").map_err(db)?,
            engine::parse_rarity(&row.try_get::<String, _>("rarity").map_err(db)?),
        ));
    }
    Ok(pool)
}

const OFFER_WINDOW_SECS: i64 = 6 * 60 * 60;
const OFFER_COUNT: usize = 5;

fn offer_price(rarity: &str) -> i32 {
    match rarity {
        "rare" => 80,
        "epic" => 160,
        "legendary" => 320,
        _ => 40,
    }
}

fn offer_rank(slot: i64, id: Uuid) -> u64 {
    let mut hash = (slot as u64).wrapping_mul(0x9E37_79B1_85EB_CA87);
    for byte in id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01B3);
    }
    hash
}

fn offer_window(now: chrono::DateTime<Utc>) -> (i64, chrono::DateTime<Utc>) {
    let slot = now.timestamp().div_euclid(OFFER_WINDOW_SECS);
    let ends = chrono::DateTime::from_timestamp(slot.saturating_add(1).saturating_mul(OFFER_WINDOW_SECS), 0)
        .unwrap_or(now);
    (slot, ends)
}

struct OfferPick {
    id: Uuid,
    owned: bool,
    price: i32,
    rarity: String,
    body: Value,
}

async fn load_offer_picks(
    conn: &mut sqlx::PgConnection,
    user_id: Uuid,
    slot: i64,
) -> Result<Vec<OfferPick>, ApiError> {
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.year_start, a.year_end, a.rarity::text AS rarity, \
                ar.id AS artist_id, ar.name_ru AS artist, \
                g.id AS genre_id, g.slug AS genre_slug, g.name_ru AS genre_name, \
                img.path, (c.id IS NOT NULL) AS owned \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN cards c ON c.artwork_id = a.id AND c.user_id = $1 \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role = 'thumb' LIMIT 1 \
         ) img ON true \
         WHERE a.published AND NOT a.hidden",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut ranked: Vec<(u64, OfferPick)> = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.try_get("id").map_err(db)?;
        let rarity: String = row.try_get("rarity").map_err(db)?;
        let owned: bool = row.try_get("owned").map_err(db)?;
        let year_start: Option<i32> = row.try_get("year_start").map_err(db)?;
        let year_end: Option<i32> = row.try_get("year_end").map_err(db)?;
        let path: Option<String> = row.try_get("path").map_err(db)?;
        let price = offer_price(&rarity);
        let body = json!({
            "artwork_id": id,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "artist": row.try_get::<Option<String>, _>("artist").map_err(db)?,
            "artist_id": row.try_get::<Option<Uuid>, _>("artist_id").map_err(db)?,
            "year": year_label(year_start, year_end),
            "image_url": path
                .map(|path| media_url(&path))
                .unwrap_or_else(|| media_url(&format!("images/{id}/thumb.jpg"))),
            "rarity": rarity,
            "genre_id": row.try_get::<Option<Uuid>, _>("genre_id").map_err(db)?,
            "genre_slug": row.try_get::<Option<String>, _>("genre_slug").map_err(db)?,
            "genre_name": row.try_get::<Option<String>, _>("genre_name").map_err(db)?,
            "owned": owned,
            "price": price,
        });
        ranked.push((
            offer_rank(slot, id),
            OfferPick {
                id,
                owned,
                price,
                rarity,
                body,
            },
        ));
    }
    ranked.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.id.cmp(&right.1.id)));
    ranked.truncate(OFFER_COUNT);
    Ok(ranked.into_iter().map(|(_, pick)| pick).collect())
}

pub async fn offers(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let (slot, ends) = offer_window(Utc::now());
    let mut conn = state.pool.acquire().await.map_err(db)?;
    let picks = load_offer_picks(&mut conn, user_id, slot).await?;
    Ok(json!({
        "ends_at": ends.to_rfc3339(),
        "window_seconds": OFFER_WINDOW_SECS,
        "items": picks.iter().map(|pick| pick.body.clone()).collect::<Vec<_>>(),
    }))
}

pub async fn buy_offer(
    state: &AppState,
    user_id: Uuid,
    artwork_id: Uuid,
    idem: Option<String>,
) -> Result<Value, ApiError> {
    let key = idem.unwrap_or_else(|| Uuid::new_v4().to_string());
    let stored = format!("offer:{user_id}:{key}");
    let mut tx = state.pool.begin().await.map_err(db)?;
    let prior: Option<Value> = sqlx::query_scalar("SELECT meta FROM ledger WHERE idempotency_key = $1")
        .bind(&stored)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
    if let Some(mut meta) = prior {
        if let Some(object) = meta.as_object_mut() {
            object.insert("replayed".into(), json!(true));
        }
        tx.commit().await.map_err(db)?;
        return Ok(meta);
    }
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let (slot, _) = offer_window(Utc::now());
    let picks = load_offer_picks(&mut tx, user_id, slot).await?;
    let found = picks.iter().find(|item| item.id == artwork_id);
    let Some(pick) = found else {
        return Err(ApiError::Conflict(json!({"error": "not_offered"})));
    };
    if pick.owned {
        return Err(ApiError::Conflict(json!({"error": "already_owned"})));
    }
    let price = pick.price;
    let rarity = engine::parse_rarity(&pick.rarity);
    let coins = balance(&mut tx, user_id, "coins").await?;
    if coins < i64::from(price) {
        return Err(ApiError::Conflict(json!({
            "error": "insufficient_coins",
            "balance": coins,
            "cost": price,
        })));
    }
    let drawn = heart_domain::DrawnCard {
        card_id: artwork_id.to_string(),
        rarity,
        is_new: true,
        shards: 0,
    };
    let card = grant_drawn(&mut tx, state, user_id, &drawn, "unused").await?;
    let body = json!({
        "replayed": false,
        "price": price,
        "cost": price,
        "coins": coins - i64::from(price),
        "cards": [card],
    });
    let paid = post_ledger(&mut tx, user_id, "coins", -i64::from(price), "offer", &stored, body.clone()).await?;
    if !paid {
        return Err(ApiError::Conflict(json!({"error": "conflict"})));
    }
    track(&mut tx, user_id, "offer_buy", json!({"artwork_id": artwork_id, "price": price})).await?;
    tx.commit().await.map_err(db)?;
    Ok(body)
}

async fn grant_drawn(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    drawn: &heart_domain::DrawnCard,
    shard_key: &str,
) -> Result<Value, ApiError> {
    let artwork_id = Uuid::parse_str(&drawn.card_id).map_err(|_| ApiError::Internal("bad card id".into()))?;
    let face = sqlx::query(
        "SELECT a.title_ru, a.year_start, a.year_end, ar.name_ru AS artist, img.path \
         FROM artworks a \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN LATERAL ( \
            SELECT path FROM images WHERE artwork_id = a.id AND role = 'thumb' LIMIT 1 \
         ) img ON true \
         WHERE a.id = $1",
    )
    .bind(artwork_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let title: String = face.try_get("title_ru").map_err(db)?;
    let year_start: Option<i32> = face.try_get("year_start").map_err(db)?;
    let year_end: Option<i32> = face.try_get("year_end").map_err(db)?;
    let artist: Option<String> = face.try_get("artist").map_err(db)?;
    let path: Option<String> = face.try_get("path").map_err(db)?;
    let image_url = path
        .map(|path| media_url(&path))
        .unwrap_or_else(|| media_url(&format!("images/{artwork_id}/thumb.jpg")));
    let already_visible: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM visible_artworks($1) v WHERE v.artwork_id = $2)",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let early = drawn.is_new && !already_visible;
    let rarity = engine::rarity_name(drawn.rarity);
    let card_id = if drawn.is_new {
        let card_id = Uuid::new_v4();
        let mastered = engine::advance_mastery(heart_domain::MasteryCard::unseen(), MasteryEvent::Acquired, engine::today(), &state.config);
        sqlx::query(
            "INSERT INTO cards (id, user_id, artwork_id, count, rarity, mastery, correct_days, formats_mask, \
             last_correct_on, next_review_on, interval_days, read_encyclopedia) \
             VALUES ($1, $2, $3, 1, $4::rarity, $5::mastery_level, $6, $7, $8, $9, $10, $11)",
        )
        .bind(card_id)
        .bind(user_id)
        .bind(artwork_id)
        .bind(rarity)
        .bind(engine::level_name(mastered.level))
        .bind(mastered.credited_days as i32)
        .bind(engine::pack_mask(&mastered))
        .bind(mastered.last_credit_day.and_then(engine::date_from_day))
        .bind(mastered.due_day.and_then(engine::date_from_day))
        .bind(engine::interval_days(&mastered, &state.config))
        .bind(mastered.read_encyclopedia)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
        if let Some(due) = mastered.due_day.and_then(engine::date_from_day) {
            sqlx::query(
                "INSERT INTO review_schedule (user_id, card_id, interval_days, due_on, last_result) \
                 VALUES ($1, $2, $3, $4, NULL) ON CONFLICT DO NOTHING",
            )
            .bind(user_id)
            .bind(card_id)
            .bind(engine::interval_days(&mastered, &state.config).max(1))
            .bind(due)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
        }
        card_id
    } else {
        let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM cards WHERE user_id = $1 AND artwork_id = $2")
            .bind(user_id)
            .bind(artwork_id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db)?;
        let card_id = if let Some(card_id) = existing {
            sqlx::query("UPDATE cards SET count = count + 1 WHERE id = $1")
                .bind(card_id)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            card_id
        } else {
            let card_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO cards (id, user_id, artwork_id, count, rarity, mastery) VALUES ($1, $2, $3, 1, $4::rarity, 'seen')",
            )
            .bind(card_id)
            .bind(user_id)
            .bind(artwork_id)
            .bind(rarity)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
            card_id
        };
        if drawn.shards > 0 {
            post_ledger(
                tx,
                user_id,
                "shards",
                i64::from(drawn.shards),
                "duplicate",
                shard_key,
                json!({"artwork_id": artwork_id}),
            )
            .await?;
        }
        card_id
    };
    Ok(json!({
        "card_id": card_id,
        "artwork_id": artwork_id,
        "title_ru": title,
        "rarity": rarity,
        "duplicate": !drawn.is_new,
        "early": early,
        "shards": drawn.shards,
        "image_url": image_url,
        "artist": artist,
        "year": year_label(year_start, year_end),
    }))
}

pub async fn craft(state: &AppState, user_id: Uuid, artwork_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let row = sqlx::query(
        "SELECT a.rarity::text AS rarity, a.genre_id, a.published, a.hidden \
         FROM artworks a WHERE a.id = $1",
    )
    .bind(artwork_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let published: bool = row.try_get("published").map_err(db)?;
    let hidden: bool = row.try_get("hidden").map_err(db)?;
    if !published || hidden {
        return Err(ApiError::NotFound);
    }
    let owned: Option<Uuid> = sqlx::query_scalar("SELECT id FROM cards WHERE user_id = $1 AND artwork_id = $2")
        .bind(user_id)
        .bind(artwork_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
    if owned.is_some() {
        return Err(ApiError::Conflict(json!({"error": "already_owned"})));
    }
    let rarity = engine::parse_rarity(&row.try_get::<String, _>("rarity").map_err(db)?);
    let genre_id: Option<Uuid> = row.try_get("genre_id").map_err(db)?;
    let known: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM cards c JOIN artworks a ON a.id = c.artwork_id \
         WHERE c.user_id = $1 AND a.genre_id = $2 AND c.mastery IN ('known', 'master')",
    )
    .bind(user_id)
    .bind(genre_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let shards = balance(&mut tx, user_id, "shards").await?;
    let check = engine::can_craft(rarity, shards, known.max(0) as u32, &state.config);
    if !check.allowed {
        return Err(ApiError::Conflict(json!({
            "error": "cannot_craft",
            "shard_cost": check.shard_cost,
            "balance": shards,
            "blocked_by_shards": check.blocked_by_shards,
            "blocked_by_knowledge": check.blocked_by_knowledge,
            "known_in_genre": known,
            "required": state.config.craft.legend_known_required,
        })));
    }
    let paid = post_ledger(
        &mut tx,
        user_id,
        "shards",
        -i64::from(check.shard_cost),
        "craft",
        &format!("craft:{user_id}:{artwork_id}"),
        json!({"artwork_id": artwork_id}),
    )
    .await?;
    if !paid {
        return Err(ApiError::Conflict(json!({"error": "already_crafted"})));
    }
    let drawn = heart_domain::DrawnCard {
        card_id: artwork_id.to_string(),
        rarity,
        is_new: true,
        shards: 0,
    };
    let card = grant_drawn(&mut tx, state, user_id, &drawn, "unused").await?;
    let left = balance(&mut tx, user_id, "shards").await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"card": card, "shards": left, "shard_cost": check.shard_cost}))
}

pub async fn next_question(state: &AppState, user_id: Uuid, mode: Option<&str>, onboarding: bool) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let arts = load_arts(&mut tx, user_id).await?;
    if arts.is_empty() {
        return Err(ApiError::Conflict(json!({"error": "no_content", "message": "catalog is empty"})));
    }
    let genres = load_genres(&mut tx).await?;
    let today = engine::today();
    let accuracy = accuracy_of(&mut tx, user_id).await?;
    let difficulty = engine::difficulty_hint(accuracy, &state.config);
    let bonuses = showcase_of(&mut tx, user_id, &state.config).await?;
    let eye = precise_eye_ready(&mut tx, user_id, today, &bonuses).await?;
    if onboarding || mode == Some("style") && onboarding {
        let body = make_style(&mut tx, user_id, &arts, &genres, difficulty, true, false, None, eye).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    if let Some(mode) = mode {
        let body = make_mode(&mut tx, state, user_id, mode, &arts, &genres, difficulty, false, None, eye).await?;
        tx.commit().await.map_err(db)?;
        return Ok(body);
    }
    let reviews_today: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM question_log WHERE user_id = $1 AND (shown_at AT TIME ZONE 'UTC')::date = $2 \
         AND COALESCE(payload->>'repetition', 'false') = 'true'",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    if reviews_today < 5 {
        if let Some(artwork_id) = due_artwork(&mut tx, user_id, today).await? {
            if arts.iter().any(|art| art.id == artwork_id) {
                if let Ok(body) = make_style(&mut tx, user_id, &arts, &genres, difficulty, false, true, Some(artwork_id), eye).await {
                    tx.commit().await.map_err(db)?;
                    return Ok(body);
                }
            }
        }
    }
    let daily_id: Option<Uuid> = sqlx::query_scalar("SELECT artwork_id FROM daily_challenges WHERE day = $1")
        .bind(today)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db)?;
    if let Some(artwork_id) = daily_id {
        for step in ["daily_genre", "daily_era", "daily_region", "bonus_author", "bonus_title"] {
            let done: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM question_log WHERE user_id = $1 AND mode = $2::question_mode \
                 AND (shown_at AT TIME ZONE 'UTC')::date = $3 AND answered_at IS NOT NULL)",
            )
            .bind(user_id)
            .bind(step)
            .bind(today)
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
            if done {
                continue;
            }
            if let Ok(body) = make_mode(&mut tx, state, user_id, step, &arts, &genres, difficulty, false, Some(artwork_id), eye).await {
                tx.commit().await.map_err(db)?;
                return Ok(body);
            }
        }
    }
    let asked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM question_log WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    let fallback = ["style", "older_younger", "odd_one_out"][(asked as usize) % 3];
    for step in [fallback, "style", "older_younger", "odd_one_out"] {
        if let Ok(body) = make_mode(&mut tx, state, user_id, step, &arts, &genres, difficulty, false, None, eye).await {
            tx.commit().await.map_err(db)?;
            return Ok(body);
        }
    }
    Err(ApiError::Conflict(json!({"error": "no_content", "message": "not enough catalog rows for a question"})))
}

async fn make_mode(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    mode: &str,
    arts: &[Art],
    genres: &[GenreName],
    difficulty: heart_domain::Difficulty,
    repetition: bool,
    focus: Option<Uuid>,
    eye: bool,
) -> Result<Value, ApiError> {
    match mode {
        "style" | "daily_genre" => {
            let pool: Vec<Art> = if let Some(id) = focus {
                let mut picked = arts.iter().filter(|art| art.id == id).cloned().collect::<Vec<_>>();
                if picked.is_empty() {
                    return Err(ApiError::Conflict(json!({"error": "no_content"})));
                }
                picked.extend(arts.iter().filter(|art| art.id != id).cloned());
                picked
            } else {
                arts.to_vec()
            };
            make_style(tx, user_id, &pool, genres, difficulty, false, repetition || focus.is_some() && mode != "daily_genre" && repetition, focus, eye).await
        }
        "older_younger" => make_older(tx, user_id, arts, difficulty, repetition).await,
        "odd_one_out" => make_odd(tx, user_id, arts, difficulty, repetition).await,
        "daily_era" | "daily_region" | "bonus_author" | "bonus_title" => {
            let art = focus.and_then(|id| arts.iter().find(|art| art.id == id)).or_else(|| arts.first());
            let Some(art) = art else {
                return Err(ApiError::Conflict(json!({"error": "no_content"})));
            };
            make_daily_step(tx, state, user_id, mode, art, arts, genres, difficulty).await
        }
        _ => Err(ApiError::bad("unknown mode")),
    }
}

async fn make_style(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    arts: &[Art],
    genres: &[GenreName],
    difficulty: heart_domain::Difficulty,
    onboarding: bool,
    repetition: bool,
    focus: Option<Uuid>,
    eye: bool,
) -> Result<Value, ApiError> {
    let art = focus
        .and_then(|id| arts.iter().find(|art| art.id == id))
        .or_else(|| arts.iter().find(|art| art.genre_slug.is_some()))
        .ok_or_else(|| ApiError::Conflict(json!({"error": "no_content"})))?;
    let correct = art.genre_slug.clone().ok_or_else(|| ApiError::Conflict(json!({"error": "no_content"})))?;
    let neighbors: Vec<String> = genres.iter().filter(|genre| genre.slug != correct).map(|genre| genre.slug.clone()).collect();
    let mut rng = engine::fresh_rng();
    let mut built = build_style_question(&art.id.to_string(), &correct, &neighbors, difficulty, &mut rng).map_err(|_| {
        ApiError::Conflict(json!({"error": "no_content"}))
    })?;
    let mut used_eye = false;
    if eye && built.options.len() > 2 {
        if let Some(index) = built.options.iter().position(|option| option != &built.correct_genre) {
            built.options.remove(index);
            used_eye = true;
        }
    }
    let options: Vec<Value> = built
        .options
        .iter()
        .map(|slug| json!({"id": slug, "label": genre_label(genres, slug)}))
        .collect();
    let payload = json!({
        "correct_option": built.correct_genre,
        "subject_artwork_id": art.id,
        "difficulty": engine::difficulty_name(difficulty),
        "repetition": repetition,
        "onboarding": onboarding,
        "answer_kind": "choice",
        "fame_score": art.fame,
        "genre": correct,
        "precise_eye": used_eye,
    });
    let mode = if repetition { "style" } else { "style" };
    let _ = mode;
    store_question(tx, user_id, "style", payload, json!({
        "mode": "style",
        "repetition": repetition,
        "onboarding": onboarding,
        "answer_kind": "choice",
        "artworks": [art_view(art, true, true)],
        "options": options,
    })).await
}

async fn make_older(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    arts: &[Art],
    difficulty: heart_domain::Difficulty,
    repetition: bool,
) -> Result<Value, ApiError> {
    let dated: Vec<&Art> = arts.iter().filter(|art| art.year.is_some()).collect();
    if dated.len() < 2 {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    }
    let mut pair = None;
    for left in dated.iter().take(12) {
        for right in dated.iter().take(12) {
            if left.id != right.id && left.year != right.year {
                pair = Some((*left, *right));
                break;
            }
        }
        if pair.is_some() {
            break;
        }
    }
    let Some((left, right)) = pair else {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    };
    let mut rng = engine::fresh_rng();
    let built = build_older_younger(
        DatedArt { id: left.id.to_string(), year: left.year.unwrap_or(0) },
        DatedArt { id: right.id.to_string(), year: right.year.unwrap_or(0) },
        &mut rng,
    )
    .map_err(|_| ApiError::Conflict(json!({"error": "no_content"})))?;
    let by_id = |id: &str| if left.id.to_string() == id { left } else { right };
    let options = vec![
        json!({"id": built.left_id, "label": by_id(&built.left_id).title_ru}),
        json!({"id": built.right_id, "label": by_id(&built.right_id).title_ru}),
    ];
    store_question(tx, user_id, "older_younger", json!({
        "correct_option": built.correct_id,
        "subject_artwork_id": built.correct_id,
        "difficulty": engine::difficulty_name(difficulty),
        "repetition": repetition,
        "onboarding": false,
        "answer_kind": "choice",
        "fame_score": left.fame.max(right.fame),
        "genre": left.genre_slug,
    }), json!({
        "mode": "older_younger",
        "repetition": repetition,
        "onboarding": false,
        "answer_kind": "choice",
        "artworks": [art_view(left, true, true), art_view(right, true, true)],
        "options": options,
    })).await
}

async fn make_odd(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    arts: &[Art],
    difficulty: heart_domain::Difficulty,
    repetition: bool,
) -> Result<Value, ApiError> {
    let mut by_genre: HashMap<String, Vec<&Art>> = HashMap::new();
    for art in arts {
        if let (Some(slug), Some(_)) = (&art.genre_slug, art.year) {
            by_genre.entry(slug.clone()).or_default().push(art);
        }
    }
    let Some((majority, others)) = by_genre.iter().find(|(_, group)| group.len() >= 3) else {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    };
    let Some(odd) = by_genre.iter().find(|(slug, group)| slug.as_str() != majority.as_str() && !group.is_empty()) else {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    };
    let selected = [others[0], others[1], others[2], odd.1[0]];
    let tagged = [
        tagged(selected[0]),
        tagged(selected[1]),
        tagged(selected[2]),
        tagged(selected[3]),
    ];
    let mut rng = engine::fresh_rng();
    let built = build_odd_one_out(tagged, &mut rng).map_err(|_| ApiError::Conflict(json!({"error": "no_content"})))?;
    let options: Vec<Value> = built
        .ids
        .iter()
        .map(|id| {
            let art = selected.iter().find(|art| art.id.to_string() == *id).unwrap_or(&selected[0]);
            json!({"id": id, "label": art.title_ru})
        })
        .collect();
    let views: Vec<Value> = built
        .ids
        .iter()
        .filter_map(|id| selected.iter().find(|art| art.id.to_string() == *id).map(|art| art_view(art, true, true)))
        .collect();
    let subject = selected.iter().find(|art| art.id.to_string() == built.odd_id).unwrap_or(&selected[0]);
    store_question(tx, user_id, "odd_one_out", json!({
        "correct_option": built.odd_id,
        "subject_artwork_id": built.odd_id,
        "difficulty": engine::difficulty_name(difficulty),
        "repetition": repetition,
        "onboarding": false,
        "answer_kind": "choice",
        "fame_score": subject.fame,
        "genre": subject.genre_slug,
    }), json!({
        "mode": "odd_one_out",
        "repetition": repetition,
        "onboarding": false,
        "answer_kind": "choice",
        "artworks": views,
        "options": options,
    })).await
}

fn tagged(art: &Art) -> TaggedArt {
    TaggedArt {
        id: art.id.to_string(),
        genre: art.genre_slug.clone().unwrap_or_default(),
        year: art.year.unwrap_or(1800),
    }
}

async fn make_daily_step(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    mode: &str,
    art: &Art,
    arts: &[Art],
    genres: &[GenreName],
    difficulty: heart_domain::Difficulty,
) -> Result<Value, ApiError> {
    let genre = art.genre_slug.clone().unwrap_or_default();
    if genre.is_empty() || art.year.is_none() {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    }
    let neighbors: Vec<String> = genres.iter().filter(|item| item.slug != genre).map(|item| item.slug.clone()).collect();
    let (region, region_real) = region_of(tx, art.id).await?;
    let distractors = if region_real { regions_except(tx, &region).await? } else { vec!["север".into(), "юг".into(), "восток".into()] };
    let aliases = aliases_of(tx, art).await?;
    let mut rng = engine::fresh_rng();
    let built = build_daily(
        DailySource {
            artwork_id: art.id.to_string(),
            genre: genre.clone(),
            year: art.year.unwrap_or(1800),
            region: if region_real { region.clone() } else { "не указан".into() },
            author_aliases: aliases.author.clone(),
            title_aliases: aliases.title.clone(),
            sitelinks: art.fame.max(0) as u32,
        },
        &neighbors,
        &distractors,
        &mut rng,
        &state.config,
    )
    .map_err(|_| ApiError::Conflict(json!({"error": "no_content"})))?;
    let (correct, options, answer_kind, show_title, show_artist) = match mode {
        "daily_era" => (
            built.correct_era.year_range().to_string(),
            built.era_options.iter().map(|era| json!({"id": era.year_range(), "label": era.year_range()})).collect(),
            "choice",
            true,
            true,
        ),
        "daily_region" if region_real => (
            built.correct_region.clone(),
            built.region_options.iter().map(|name| json!({"id": name, "label": name})).collect(),
            "choice",
            true,
            true,
        ),
        "bonus_author" => {
            let choice = difficulty != heart_domain::Difficulty::Harder;
            if choice {
                let mut names = aliases.author.clone();
                for other in arts.iter().filter_map(|item| item.artist_ru.clone()) {
                    if names.len() >= 4 { break; }
                    if !names.iter().any(|name| name.eq_ignore_ascii_case(&other)) { names.push(other); }
                }
                if names.len() < 2 {
                    return Err(ApiError::Conflict(json!({"error": "no_content"})));
                }
                let correct = names.first().cloned().unwrap_or_default();
                let mut rng = engine::fresh_rng();
                heart_domain::rng::shuffle(&mut rng, &mut names);
                (
                    correct,
                    names.iter().map(|name| json!({"id": name, "label": name})).collect(),
                    "choice",
                    true,
                    false,
                )
            } else {
                (String::new(), Vec::new(), "text", true, false)
            }
        }
        "bonus_title" => (String::new(), Vec::new(), "text", false, true),
        _ => (
            built.correct_genre.clone(),
            built.genre_options.iter().map(|slug| json!({"id": slug, "label": genre_label(genres, slug)})).collect(),
            "choice",
            true,
            true,
        ),
    };
    if mode == "daily_region" && !region_real {
        return Err(ApiError::Conflict(json!({"error": "no_content"})));
    }
    let correct_option = if mode == "bonus_author" && answer_kind == "text" {
        aliases.author.first().cloned().unwrap_or_default()
    } else if mode == "bonus_title" {
        aliases.title.first().cloned().unwrap_or_else(|| art.title_ru.clone())
    } else if mode == "bonus_author" {
        correct
    } else {
        correct
    };
    store_question(tx, user_id, mode, json!({
        "correct_option": correct_option,
        "aliases": if mode == "bonus_title" { aliases.title } else { aliases.author },
        "subject_artwork_id": art.id,
        "difficulty": engine::difficulty_name(difficulty),
        "repetition": false,
        "onboarding": false,
        "answer_kind": answer_kind,
        "fame_score": art.fame,
        "genre": genre,
        "daily": true,
    }), json!({
        "mode": mode,
        "repetition": false,
        "onboarding": false,
        "answer_kind": answer_kind,
        "artworks": [art_view(art, show_title, show_artist)],
        "options": options,
    })).await
}

struct AliasSet {
    author: Vec<String>,
    title: Vec<String>,
}

async fn aliases_of(tx: &mut Tx<'_>, art: &Art) -> Result<AliasSet, ApiError> {
    let mut title = vec![art.title_ru.clone()];
    if let Some(en) = &art.title_en {
        title.push(en.clone());
    }
    let extra: Vec<String> = sqlx::query_scalar("SELECT text FROM aliases WHERE artwork_id = $1")
        .bind(art.id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    title.extend(extra);
    let mut author = Vec::new();
    if let Some(name) = &art.artist_ru {
        author.push(name.clone());
    }
    if let Some(name) = &art.artist_en {
        author.push(name.clone());
    }
    if let Some(artist_id) = art.artist_id {
        let extra: Vec<String> = sqlx::query_scalar("SELECT text FROM aliases WHERE artist_id = $1")
            .bind(artist_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(db)?;
        author.extend(extra);
    }
    Ok(AliasSet { author, title })
}

async fn region_of(tx: &mut Tx<'_>, artwork_id: Uuid) -> Result<(String, bool), ApiError> {
    let name: Option<String> = sqlx::query_scalar(
        "SELECT t.name_ru FROM tags t JOIN artwork_tags at ON at.tag_id = t.id \
         WHERE at.artwork_id = $1 AND t.kind IN ('region', 'country', 'place') LIMIT 1",
    )
    .bind(artwork_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(match name {
        Some(name) => (name, true),
        None => (String::new(), false),
    })
}

async fn regions_except(tx: &mut Tx<'_>, current: &str) -> Result<Vec<String>, ApiError> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT name_ru FROM tags WHERE kind IN ('region', 'country', 'place') AND name_ru <> $1 LIMIT 8",
    )
    .bind(current)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    Ok(rows)
}

async fn store_question(tx: &mut Tx<'_>, user_id: Uuid, mode: &str, payload: Value, mut body: Value) -> Result<Value, ApiError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO question_log (id, user_id, mode, payload, idempotency_key) \
         VALUES ($1, $2, $3::question_mode, $4, $5)",
    )
    .bind(id)
    .bind(user_id)
    .bind(mode)
    .bind(&payload)
    .bind(format!("question:{id}"))
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if let Some(object) = body.as_object_mut() {
        object.insert("question_id".into(), json!(id));
    }
    Ok(body)
}

pub async fn answer(state: &AppState, user_id: Uuid, question_id: Uuid, option_id: Option<String>, text: Option<String>, idem: Option<String>) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    let key = idem.unwrap_or_else(|| format!("q:{question_id}"));
    if let Some(previous) = find_answer_replay(&mut tx, user_id, &key).await? {
        tx.commit().await.map_err(db)?;
        return Ok(previous);
    }
    let row = sqlx::query(
        "SELECT mode::text AS mode, payload, answered_at, reward, energy_spent, shown_at \
         FROM question_log WHERE id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(question_id)
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::NotFound);
    };
    let mode: String = row.try_get("mode").map_err(db)?;
    let mut payload: Value = row.try_get("payload").map_err(db)?;
    let answered_at: Option<chrono::DateTime<Utc>> = row.try_get("answered_at").map_err(db)?;
    let shown_at: chrono::DateTime<Utc> = row.try_get("shown_at").map_err(db)?;
    let energy_spent_before: i32 = row.try_get("energy_spent").map_err(db)?;
    if answered_at.is_some() {
        let mut reward: Value = row.try_get("reward").map_err(db)?;
        flag_replay(&mut reward);
        tx.commit().await.map_err(db)?;
        return Ok(reward);
    }
    let attempt_option = option_id.clone().unwrap_or_default();
    let attempt_text = text.clone().unwrap_or_default();
    if payload.get("second_chance_used").and_then(|v| v.as_bool()) == Some(true)
        && payload.get("attempt_key").and_then(|v| v.as_str()) == Some(key.as_str())
        && payload.get("attempt_option").and_then(|v| v.as_str()) == Some(attempt_option.as_str())
        && payload.get("attempt_text").and_then(|v| v.as_str()) == Some(attempt_text.as_str())
    {
        tx.commit().await.map_err(db)?;
        return Ok(json!({"correct": false, "second_chance": true, "retry": true, "question_id": question_id}));
    }
    let answer_kind = payload.get("answer_kind").and_then(|v| v.as_str()).unwrap_or("choice");
    let correct_option = payload.get("correct_option").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let (correct, verdict) = grade(&payload, answer_kind, option_id.as_deref(), text.as_deref())?;
    let now = Utc::now();
    let elapsed_ms = (now - shown_at).num_milliseconds().max(0) as u64;
    let fast = engine::is_fast_answer(elapsed_ms, &state.config);
    let today = engine::today();
    let final_attempt = payload.get("second_chance_used").and_then(|v| v.as_bool()) == Some(true) || correct;
    let genre = payload.get("genre").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let bonuses = showcase_of(&mut tx, user_id, &state.config).await?;
    let usage = bonus_usage(&mut tx, user_id, today).await?;
    let can_retry = !correct
        && payload.get("second_chance_used").and_then(|v| v.as_bool()) != Some(true)
        && second_chance_available(&bonuses, &genre, &usage, engine::day_number(today));
    if can_retry {
        if energy_spent_before == 0 {
            let state_energy = load_energy(&mut tx, user_id).await?;
            let spent = engine::spend(state_energy, now.timestamp(), &state.config);
            save_energy(&mut tx, user_id, spent.state()).await?;
            let spent_n = if spent.is_free_practice() { 0 } else { 1 };
            payload["energy_spent_saved"] = json!(spent_n);
        }
        payload["second_chance_used"] = json!(true);
        payload["attempt_key"] = json!(key);
        payload["attempt_option"] = json!(attempt_option);
        payload["attempt_text"] = json!(attempt_text);
        sqlx::query("UPDATE question_log SET payload = $2, energy_spent = $3, fast = $4 WHERE id = $1")
            .bind(question_id)
            .bind(&payload)
            .bind(payload.get("energy_spent_saved").and_then(|v| v.as_i64()).unwrap_or(1) as i32)
            .bind(fast)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        tx.commit().await.map_err(db)?;
        return Ok(json!({"correct": false, "second_chance": true, "retry": true, "question_id": question_id, "fast": fast}));
    }
    let _ = final_attempt;
    let free = if energy_spent_before > 0 {
        payload.get("energy_spent_saved").and_then(|v| v.as_i64()).unwrap_or(1) == 0
    } else {
        let state_energy = load_energy(&mut tx, user_id).await?;
        let spent = engine::spend(state_energy, now.timestamp(), &state.config);
        let free = spent.is_free_practice();
        save_energy(&mut tx, user_id, spent.state()).await?;
        free
    };
    let energy_spent = if free { 0 } else { 1 };
    let onboarding = payload.get("onboarding").and_then(|v| v.as_bool()).unwrap_or(false) && mode == "style";
    let fame = payload.get("fame_score").and_then(|v| v.as_i64()).unwrap_or(0).max(0) as u32;
    let famous = engine::is_famous(fame, &state.config);
    let difficulty = engine::parse_difficulty(payload.get("difficulty").and_then(|v| v.as_str()).unwrap_or("steady"));
    let (quiz, author, title_bonus) = if correct && !onboarding {
        match mode.as_str() {
            "bonus_author" => (0, engine::author_title_bonus(true, false, famous, &state.config).author, 0),
            "bonus_title" => (0, 0, engine::author_title_bonus(false, true, famous, &state.config).title),
            _ => (engine::quiz_coins(difficulty, &state.config), 0, 0),
        }
    } else {
        (0, 0, 0)
    };
    let recent_fast = recent_fast_count(&mut tx, user_id).await? + u32::from(fast);
    let payout = engine::settle_quiz(quiz, author, title_bonus, free || !correct, elapsed_ms, recent_fast, &state.config);
    let mut coins = if onboarding { 0 } else { engine::with_museum(payout.coins, &genre, &bonuses) };
    let mut onboarding_grant = 0u32;
    if onboarding {
        let previous: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM question_log WHERE user_id = $1 AND mode = 'style' AND answered_at IS NOT NULL \
             AND payload->>'onboarding' = 'true'",
        )
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
        let already: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM ledger WHERE idempotency_key = $1)")
            .bind(format!("onboarding:{user_id}"))
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if !already && previous + 1 >= 3 {
            onboarding_grant = engine::onboarding_coins(&state.config);
            post_ledger(&mut tx, user_id, "coins", i64::from(onboarding_grant), "onboarding", &format!("onboarding:{user_id}"), json!({})).await?;
        }
        coins = onboarding_grant;
    } else if coins > 0 {
        post_ledger(&mut tx, user_id, "coins", i64::from(coins), "answer", &format!("answer:{key}:coins"), json!({"question_id": question_id})).await?;
    }
    let repetition = payload.get("repetition").and_then(|v| v.as_bool()).unwrap_or(false);
    let mastery_json = apply_answer_mastery(&mut tx, state, user_id, &payload, &mode, correct, repetition, text.is_some(), today).await?;
    push_accuracy(&mut tx, user_id, correct).await?;
    let response = json!({
        "question_id": question_id,
        "correct": correct,
        "verdict": verdict,
        "correct_option": correct_option,
        "energy_spent": energy_spent,
        "free_practice": free,
        "coins": coins,
        "shards": 0,
        "fast": fast,
        "onboarding_grant": onboarding_grant,
        "mastery": mastery_json,
        "explanation": explanation_of(&mut tx, &payload).await?,
        "idempotency_key": key,
        "replayed": false,
    });
    sqlx::query(
        "UPDATE question_log SET answered_at = now(), correct = $2, reward = $3, energy_spent = $4, fast = $5 WHERE id = $1",
    )
    .bind(question_id)
    .bind(correct)
    .bind(&response)
    .bind(energy_spent)
    .bind(fast)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    track(&mut tx, user_id, "answer", json!({"mode": mode, "correct": correct, "fast": fast})).await?;
    tx.commit().await.map_err(db)?;
    Ok(response)
}

fn grade(payload: &Value, answer_kind: &str, option_id: Option<&str>, text: Option<&str>) -> Result<(bool, &'static str), ApiError> {
    let correct_option = payload.get("correct_option").and_then(|v| v.as_str()).unwrap_or("");
    if let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) {
        let mut aliases: Vec<String> = payload
            .get("aliases")
            .and_then(|v| v.as_array())
            .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        if !correct_option.is_empty() {
            aliases.push(correct_option.to_string());
        }
        return Ok(match engine::match_answer(text, &aliases) {
            AnswerVerdict::Accept => (true, "accept"),
            AnswerVerdict::Unclear => (false, "unclear"),
            AnswerVerdict::Reject => (false, "reject"),
        });
    }
    if answer_kind == "text" {
        return Err(ApiError::bad("text answer required"));
    }
    let Some(option_id) = option_id.map(str::trim).filter(|value| !value.is_empty()) else {
        return Err(ApiError::bad("option_id required"));
    };
    Ok((option_id == correct_option, "choice"))
}

async fn apply_answer_mastery(
    tx: &mut Tx<'_>,
    state: &AppState,
    user_id: Uuid,
    payload: &Value,
    mode: &str,
    correct: bool,
    repetition: bool,
    typed: bool,
    today: NaiveDate,
) -> Result<Value, ApiError> {
    let Some(artwork_raw) = payload.get("subject_artwork_id").and_then(|v| v.as_str()) else {
        return Ok(Value::Null);
    };
    let Ok(artwork_id) = Uuid::parse_str(artwork_raw) else {
        return Ok(Value::Null);
    };
    let row = sqlx::query(
        "SELECT id, mastery::text AS mastery, correct_days, formats_mask, last_correct_on, next_review_on, read_encyclopedia \
         FROM cards WHERE user_id = $1 AND artwork_id = $2",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(Value::Null);
    };
    let card_id: Uuid = row.try_get("id").map_err(db)?;
    let mut card = card_from_row(
        &row.try_get::<String, _>("mastery").map_err(db)?,
        row.try_get("correct_days").map_err(db)?,
        row.try_get("formats_mask").map_err(db)?,
        row.try_get("last_correct_on").map_err(db)?,
        row.try_get("next_review_on").map_err(db)?,
        row.try_get("read_encyclopedia").map_err(db)?,
    );
    let before = engine::level_name(card.level).to_string();
    if correct {
        let format = match mode {
            "daily_era" => AnswerFormat::Era,
            "daily_region" => AnswerFormat::Region,
            "older_younger" => AnswerFormat::OlderYounger,
            "odd_one_out" => AnswerFormat::OddOneOut,
            "bonus_author" => AnswerFormat::Author,
            "bonus_title" => AnswerFormat::Title,
            _ => AnswerFormat::Genre,
        };
        let typed_author = mode == "bonus_author" && typed;
        let typed_title = mode == "bonus_title" && typed;
        card = engine::advance_mastery(card, engine::review(format, typed_author, typed_title), today, &state.config);
    } else if repetition {
        card = engine::advance_mastery(card, MasteryEvent::Wrong, today, &state.config);
    }
    save_mastery(tx, user_id, card_id, &card, &state.config, today, Some(correct)).await?;
    Ok(json!({
        "artwork_id": artwork_id,
        "level": engine::level_name(card.level),
        "previous": before,
    }))
}

async fn explanation_of(tx: &mut Tx<'_>, payload: &Value) -> Result<String, ApiError> {
    let Some(raw) = payload.get("subject_artwork_id").and_then(|v| v.as_str()) else {
        return Ok(String::new());
    };
    let Ok(id) = Uuid::parse_str(raw) else {
        return Ok(String::new());
    };
    let text: Option<String> = sqlx::query_scalar(
        "SELECT COALESCE(a.description_ru, g.description_ru, '') FROM artworks a \
         LEFT JOIN genres g ON g.id = a.genre_id WHERE a.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(text.unwrap_or_default().chars().take(400).collect())
}

async fn find_answer_replay(tx: &mut Tx<'_>, user_id: Uuid, key: &str) -> Result<Option<Value>, ApiError> {
    let row = sqlx::query(
        "SELECT reward FROM question_log WHERE user_id = $1 AND reward->>'idempotency_key' = $2 AND answered_at IS NOT NULL LIMIT 1",
    )
    .bind(user_id)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut reward: Value = row.try_get("reward").map_err(db)?;
    flag_replay(&mut reward);
    Ok(Some(reward))
}

fn flag_replay(reward: &mut Value) {
    if let Some(object) = reward.as_object_mut() {
        object.insert("replayed".into(), json!(true));
    }
}

async fn recent_fast_count(tx: &mut Tx<'_>, user_id: Uuid) -> Result<u32, ApiError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ( \
            SELECT fast FROM question_log WHERE user_id = $1 AND answered_at IS NOT NULL \
            ORDER BY answered_at DESC LIMIT 10 \
         ) recent WHERE fast",
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(count.max(0) as u32)
}

async fn push_accuracy(tx: &mut Tx<'_>, user_id: Uuid, correct: bool) -> Result<(), ApiError> {
    let current: Value = sqlx::query_scalar("SELECT accuracy_window FROM profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let mut window: Vec<bool> = current.as_array().map(|items| items.iter().filter_map(|item| item.as_bool()).collect()).unwrap_or_default();
    window.push(correct);
    if window.len() > 20 {
        window.drain(0..window.len() - 20);
    }
    sqlx::query("UPDATE profiles SET accuracy_window = $2 WHERE user_id = $1")
        .bind(user_id)
        .bind(json!(window))
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

async fn accuracy_of(tx: &mut Tx<'_>, user_id: Uuid) -> Result<f64, ApiError> {
    let current: Value = sqlx::query_scalar("SELECT accuracy_window FROM profiles WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let window: Vec<bool> = current.as_array().map(|items| items.iter().filter_map(|item| item.as_bool()).collect()).unwrap_or_default();
    if window.is_empty() {
        return Ok(0.65);
    }
    Ok(window.iter().filter(|item| **item).count() as f64 / window.len() as f64)
}

async fn due_artwork(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate) -> Result<Option<Uuid>, ApiError> {
    let id: Option<Uuid> = sqlx::query_scalar(
        "SELECT c.artwork_id FROM review_schedule rs JOIN cards c ON c.id = rs.card_id \
         WHERE rs.user_id = $1 AND rs.due_on <= $2 ORDER BY rs.due_on LIMIT 1",
    )
    .bind(user_id)
    .bind(today)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(id)
}

async fn showcase_of(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    cfg: &heart_domain::Config,
) -> Result<heart_domain::museum::ShowcaseBonuses, ApiError> {
    let rows = sqlx::query(
        "SELECT c.id::text AS card_id, g.slug AS genre, c.rarity::text AS rarity, \
                c.mastery::text AS mastery, g.bonus_type::text AS bonus \
         FROM museum_slots m \
         JOIN cards c ON c.id = m.card_id \
         JOIN artworks a ON a.id = c.artwork_id \
         JOIN genres g ON g.id = a.genre_id \
         WHERE m.user_id = $1 AND g.bonus_type IS NOT NULL",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut slots = Vec::new();
    for row in rows {
        let Some(kind) = engine::parse_bonus(&row.try_get::<String, _>("bonus").map_err(db)?) else { continue };
        slots.push(ShowcaseSlot {
            card_id: row.try_get("card_id").map_err(db)?,
            genre: row.try_get("genre").map_err(db)?,
            rarity: engine::parse_rarity(&row.try_get::<String, _>("rarity").map_err(db)?),
            mastery: engine::parse_level(&row.try_get::<String, _>("mastery").map_err(db)?),
            kind,
            unique: false,
        });
    }
    Ok(engine::showcase(&slots, cfg))
}

async fn precise_eye_ready(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    today: NaiveDate,
    bonuses: &heart_domain::museum::ShowcaseBonuses,
) -> Result<bool, ApiError> {
    let usage = bonus_usage(tx, user_id, today).await?;
    Ok(precise_eye_available(bonuses, &usage, engine::day_number(today)))
}

async fn bonus_usage(tx: &mut Tx<'_>, user_id: Uuid, today: NaiveDate) -> Result<BonusUsage, ApiError> {
    let eye: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM question_log WHERE user_id = $1 AND (shown_at AT TIME ZONE 'UTC')::date = $2 \
         AND payload->>'precise_eye' = 'true')",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    let genres: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT payload->>'genre' FROM question_log WHERE user_id = $1 \
         AND (shown_at AT TIME ZONE 'UTC')::date = $2 AND payload->>'second_chance_used' = 'true' \
         AND payload->>'genre' IS NOT NULL",
    )
    .bind(user_id)
    .bind(today)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let day = engine::day_number(today);
    Ok(BonusUsage {
        precise_eye_day: eye.then_some(day),
        second_chance_days: genres.into_iter().map(|genre| (genre, day)).collect(),
    })
}

/// Latest swipe is deleted. The table keeps one row per artwork, so undo does
/// not restore an older direction. A hunt created by that swipe is removed too.
pub async fn undo_swipe(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let row = sqlx::query(
        "DELETE FROM swipes WHERE user_id = $1 AND artwork_id = ( \
            SELECT artwork_id FROM swipes WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1 \
         ) RETURNING artwork_id, direction::text AS direction",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::NotFound);
    };
    let artwork_id: Uuid = row.try_get("artwork_id").map_err(db)?;
    let direction: String = row.try_get("direction").map_err(db)?;
    if direction == "hunt" {
        sqlx::query("DELETE FROM hunts WHERE user_id = $1 AND artwork_id = $2 AND active")
            .bind(user_id)
            .bind(artwork_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    Ok(json!({"undone": true, "artwork_id": artwork_id, "direction": direction}))
}

pub async fn swipe(state: &AppState, user_id: Uuid, artwork_id: Uuid, direction: &str, replace_id: Option<Uuid>) -> Result<Value, ApiError> {
    if !matches!(direction, "like" | "hunt" | "dislike" | "skip") {
        return Err(ApiError::bad("direction must be like, hunt, dislike, or skip"));
    }
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM artworks WHERE id = $1 AND published AND NOT hidden)")
        .bind(artwork_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    let previous: Option<String> = sqlx::query_scalar(
        "SELECT direction::text FROM swipes WHERE user_id = $1 AND artwork_id = $2",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if previous.as_deref() == Some("hunt") && direction != "hunt" {
        sqlx::query("DELETE FROM hunts WHERE user_id = $1 AND artwork_id = $2 AND active")
            .bind(user_id)
            .bind(artwork_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let hunt = if direction == "hunt" { Some(fill_hunt(&mut tx, user_id, artwork_id, replace_id).await?) } else { None };
    sqlx::query(
        "INSERT INTO swipes (user_id, artwork_id, direction) VALUES ($1, $2, $3::swipe_dir) \
         ON CONFLICT (user_id, artwork_id) DO UPDATE SET direction = EXCLUDED.direction, created_at = now()",
    )
    .bind(user_id)
    .bind(artwork_id)
    .bind(direction)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let today = engine::today();
    let views: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM swipes WHERE user_id = $1 AND (created_at AT TIME ZONE 'UTC')::date = $2",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let already: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM ledger WHERE user_id = $1 AND currency = 'shards' \
         AND reason = 'swipe' AND (created_at AT TIME ZONE 'UTC')::date = $2",
    )
    .bind(user_id)
    .bind(today)
    .fetch_one(&mut *tx)
    .await
    .map_err(db)?;
    let reward = engine::swipe_exploration(0, views.max(0) as u32, 0, &state.config);
    let grant = i64::from(reward.shards) - already;
    if grant > 0 {
        post_ledger(&mut tx, user_id, "shards", grant, "swipe", &format!("swipe-shard:{user_id}:{today}:{}", reward.shards), json!({"views": views})).await?;
    }
    track(&mut tx, user_id, "swipe", json!({"direction": direction, "artwork_id": artwork_id})).await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"artwork_id": artwork_id, "direction": direction, "hunt": hunt, "shards_awarded": grant.max(0)}))
}

async fn fill_hunt(tx: &mut Tx<'_>, user_id: Uuid, artwork_id: Uuid, replace_id: Option<Uuid>) -> Result<Value, ApiError> {
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM hunts WHERE user_id = $1 AND artwork_id = $2 AND active",
    )
    .bind(user_id)
    .bind(artwork_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    if let Some(id) = existing {
        return Ok(json!({"id": id, "artwork_id": artwork_id, "progress": 0}));
    }
    let slots = active_slots(tx, user_id).await?;
    if slots.len() >= 3 {
        let Some(replace_id) = replace_id else {
            return Err(ApiError::Conflict(json!({"error": "hunt_slots_full", "slots": slots})));
        };
        let removed = sqlx::query("DELETE FROM hunts WHERE id = $1 AND user_id = $2")
            .bind(replace_id)
            .bind(user_id)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
        if removed.rows_affected() == 0 {
            return Err(ApiError::bad("replace_id is not one of your hunts"));
        }
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO hunts (id, user_id, artwork_id, progress, active) VALUES ($1, $2, $3, 0, true)")
        .bind(id)
        .bind(user_id)
        .bind(artwork_id)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(json!({"id": id, "artwork_id": artwork_id, "progress": 0}))
}

pub async fn list_hunts(state: &AppState, user_id: Uuid) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let hunts = active_hunts(&mut tx, user_id, &state.config).await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"hunts": hunts}))
}

async fn active_slots(tx: &mut Tx<'_>, user_id: Uuid) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT h.id, h.artwork_id, h.progress, a.title_ru FROM hunts h \
         JOIN artworks a ON a.id = h.artwork_id WHERE h.user_id = $1 AND h.active ORDER BY h.created_at",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut hunts = Vec::new();
    for row in rows {
        hunts.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "artwork_id": row.try_get::<Uuid, _>("artwork_id").map_err(db)?,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "progress": row.try_get::<i32, _>("progress").map_err(db)?,
        }));
    }
    Ok(hunts)
}

async fn active_hunts(tx: &mut Tx<'_>, user_id: Uuid, cfg: &heart_domain::Config) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        "SELECT h.id, h.artwork_id, h.progress, a.title_ru, a.rarity::text AS rarity \
         FROM hunts h JOIN artworks a ON a.id = h.artwork_id \
         WHERE h.user_id = $1 AND h.active ORDER BY h.created_at",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut hunts = Vec::new();
    for row in rows {
        let rarity = engine::parse_rarity(&row.try_get::<String, _>("rarity").map_err(db)?);
        hunts.push(json!({
            "id": row.try_get::<Uuid, _>("id").map_err(db)?,
            "artwork_id": row.try_get::<Uuid, _>("artwork_id").map_err(db)?,
            "title_ru": row.try_get::<String, _>("title_ru").map_err(db)?,
            "progress": row.try_get::<i32, _>("progress").map_err(db)?,
            "pity": cfg.hunt_pity_packs(rarity),
        }));
    }
    Ok(hunts)
}

pub async fn create_hunt(state: &AppState, user_id: Uuid, artwork_id: Uuid, replace_id: Option<Uuid>) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM artworks WHERE id = $1 AND published AND NOT hidden)")
        .bind(artwork_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(db)?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    let hunt = fill_hunt(&mut tx, user_id, artwork_id, replace_id).await?;
    sqlx::query(
        "INSERT INTO swipes (user_id, artwork_id, direction) VALUES ($1, $2, 'hunt') \
         ON CONFLICT (user_id, artwork_id) DO UPDATE SET direction = 'hunt', created_at = now()",
    )
    .bind(user_id)
    .bind(artwork_id)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(hunt)
}

pub async fn delete_hunt(state: &AppState, user_id: Uuid, hunt_id: Uuid) -> Result<Value, ApiError> {
    let removed = sqlx::query("DELETE FROM hunts WHERE id = $1 AND user_id = $2")
        .bind(hunt_id)
        .bind(user_id)
        .execute(&state.pool)
        .await
        .map_err(db)?;
    if removed.rows_affected() == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(json!({"deleted": hunt_id}))
}

pub async fn equip(state: &AppState, user_id: Uuid, slot: i32, card_id: Option<Uuid>) -> Result<Value, ApiError> {
    if !(1..=5).contains(&slot) {
        return Err(ApiError::bad("slot must be 1 to 5"));
    }
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user_id).await?;
    ensure_shell(&mut tx, user_id, state.config.energy.max as i32).await?;
    if let Some(card_id) = card_id {
        let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM cards WHERE id = $1")
            .bind(card_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?;
        if owner != Some(user_id) {
            return Err(ApiError::bad("card must belong to you"));
        }
        sqlx::query("UPDATE museum_slots SET card_id = NULL WHERE user_id = $1 AND card_id = $2")
            .bind(user_id)
            .bind(card_id)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    sqlx::query("UPDATE museum_slots SET card_id = $3 WHERE user_id = $1 AND slot = $2")
        .bind(user_id)
        .bind(slot)
        .bind(card_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(json!({"slot": slot, "card_id": card_id}))
}

#[derive(Clone)]
struct Art {
    id: Uuid,
    title_ru: String,
    title_en: Option<String>,
    year: Option<i32>,
    fame: i32,
    genre_slug: Option<String>,
    artist_id: Option<Uuid>,
    artist_ru: Option<String>,
    artist_en: Option<String>,
    image: Option<String>,
}

struct GenreName {
    slug: String,
    name_ru: String,
}

async fn load_arts(tx: &mut Tx<'_>, user_id: Uuid) -> Result<Vec<Art>, ApiError> {
    let rows = sqlx::query(
        "SELECT a.id, a.title_ru, a.title_en, a.year_start, a.fame_score, g.slug AS genre_slug, \
                a.artist_id, ar.name_ru AS artist_ru, ar.name_en AS artist_en, img.path \
         FROM artworks a \
         LEFT JOIN genres g ON g.id = a.genre_id \
         LEFT JOIN artists ar ON ar.id = a.artist_id \
         LEFT JOIN LATERAL (SELECT path FROM images WHERE artwork_id = a.id AND role = 'thumb' LIMIT 1) img ON true \
         WHERE a.published AND NOT a.hidden \
           AND a.id IN (SELECT artwork_id FROM visible_artworks($1)) \
         ORDER BY random() LIMIT 80",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    let mut arts = Vec::new();
    for row in rows {
        arts.push(Art {
            id: row.try_get("id").map_err(db)?,
            title_ru: row.try_get("title_ru").map_err(db)?,
            title_en: row.try_get("title_en").map_err(db)?,
            year: row.try_get("year_start").map_err(db)?,
            fame: row.try_get("fame_score").map_err(db)?,
            genre_slug: row.try_get("genre_slug").map_err(db)?,
            artist_id: row.try_get("artist_id").map_err(db)?,
            artist_ru: row.try_get("artist_ru").map_err(db)?,
            artist_en: row.try_get("artist_en").map_err(db)?,
            image: row.try_get("path").map_err(db)?,
        });
    }
    Ok(arts)
}

async fn load_genres(tx: &mut Tx<'_>) -> Result<Vec<GenreName>, ApiError> {
    let rows = sqlx::query("SELECT slug, name_ru FROM genres ORDER BY sort_order")
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    let mut genres = Vec::new();
    for row in rows {
        genres.push(GenreName {
            slug: row.try_get("slug").map_err(db)?,
            name_ru: row.try_get("name_ru").map_err(db)?,
        });
    }
    Ok(genres)
}

fn genre_label(genres: &[GenreName], slug: &str) -> String {
    genres.iter().find(|genre| genre.slug == slug).map(|genre| genre.name_ru.clone()).unwrap_or_else(|| slug.to_string())
}

fn art_view(art: &Art, show_title: bool, show_artist: bool) -> Value {
    json!({
        "id": art.id,
        "title_ru": show_title.then(|| art.title_ru.clone()),
        "artist": show_artist.then(|| art.artist_ru.clone()).flatten(),
        "image_url": art.image.as_ref().map(|path| media_url(path)),
        "license": Value::Null,
    })
}
