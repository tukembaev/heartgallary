//! SQL for the game API. User-scoped statements take the session user id.

mod access;
mod account;
mod admin;
mod game;
mod knowledge;
mod notes;
mod path_tasks;
mod paths;
mod read;
mod social;
mod styles;
mod unlocks;

use chrono::{DateTime, Utc};
use heart_domain::EnergyState;
use serde_json::{json, Value};
use sqlx::{PgConnection, Row, Transaction};
use uuid::Uuid;

use crate::engine::{self, interval_days};
use crate::error::{db, ApiError};

pub use account::{
    create_guest, delete_me, export_me, maybe_user, patch_me, require_admin, require_user,
    send_magic, show_me, verify_token,
};
pub use admin::{
    admin_artworks, admin_daily, admin_reports, patch_artwork, put_daily, resolve_report,
};
pub use game::{
    answer, buy_offer, claim_daily, craft, dismantle, equip, melt, next_question, odds, offers, open_pack,
};
pub use notes::{create_note, delete_note, list_notes, patch_note};
pub use read::{
    artist, artists_by_qid, artwork, by_genre, catalog, collection, favorite_artists, genre, home, museum, search,
    set_favorite_artist,
};
pub use paths::{
    claim_quest, claim_reward, complete_node, list_paths, list_quests, node_detail, path_detail, preview_node,
    start_attempt, submit_attempt,
};
pub use styles::{calibrate_all, list_styles, open_style, patch_style, refresh_calibration};
pub use unlocks::allocate_unlocks;
pub use social::{accept_friend, create_friend, create_report, list_friends};

pub(crate) type Tx<'a> = Transaction<'a, sqlx::Postgres>;

/// Cards are always read with this predicate. User A cannot see user B.
#[allow(dead_code)]
pub const CARDS_FOR_USER_SQL: &str = "SELECT id, artwork_id, rarity::text AS rarity, mastery::text AS mastery, count \
     FROM cards WHERE user_id = $1 ORDER BY acquired_at";

#[allow(dead_code)]
pub async fn cards_for_user(conn: &mut PgConnection, user_id: Uuid) -> Result<Vec<CardRef>, ApiError> {
    let rows = sqlx::query(CARDS_FOR_USER_SQL)
        .bind(user_id)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    rows.iter()
        .map(|row| {
            Ok(CardRef {
                id: row.try_get("id").map_err(db)?,
                artwork_id: row.try_get("artwork_id").map_err(db)?,
                rarity: row.try_get("rarity").map_err(db)?,
                mastery: row.try_get("mastery").map_err(db)?,
                count: row.try_get("count").map_err(db)?,
            })
        })
        .collect()
}

#[derive(Debug)]
#[allow(dead_code)]
pub struct CardRef {
    pub id: Uuid,
    pub artwork_id: Uuid,
    pub rarity: String,
    pub mastery: String,
    pub count: i32,
}

pub async fn post_ledger(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    currency: &str,
    amount: i64,
    reason: &str,
    key: &str,
    meta: Value,
) -> Result<bool, ApiError> {
    if key.is_empty() {
        return Err(ApiError::bad("empty idempotency key"));
    }
    let inserted = sqlx::query(
        "INSERT INTO ledger (user_id, currency, amount, reason, idempotency_key, meta) \
         VALUES ($1, $2::currency, $3, $4, $5, $6) \
         ON CONFLICT (idempotency_key) DO NOTHING",
    )
    .bind(user_id)
    .bind(currency)
    .bind(amount)
    .bind(reason)
    .bind(key)
    .bind(meta)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(inserted.rows_affected() > 0)
}

pub async fn balance(tx: &mut Tx<'_>, user_id: Uuid, currency: &str) -> Result<i64, ApiError> {
    let value: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM ledger WHERE user_id = $1 AND currency = $2::currency",
    )
    .bind(user_id)
    .bind(currency)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    Ok(value)
}

pub async fn lock_user(tx: &mut Tx<'_>, user_id: Uuid) -> Result<(), ApiError> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT u.id FROM users u JOIN profiles p ON p.user_id = u.id \
         WHERE u.id = $1 AND u.deleted_at IS NULL FOR UPDATE OF p",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    found.map(|_| ()).ok_or(ApiError::Unauthorized)
}

pub async fn ensure_shell(tx: &mut Tx<'_>, user_id: Uuid, energy_max: i32) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO energy (user_id, amount, updated_at) VALUES ($1, $2, now()) \
         ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(energy_max)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO pity_counters (user_id, packs_since_epic, packs_since_legend) VALUES ($1, 0, 0) \
         ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    for slot in 1..=5 {
        sqlx::query(
            "INSERT INTO museum_slots (user_id, slot, card_id) VALUES ($1, $2, NULL) \
             ON CONFLICT (user_id, slot) DO NOTHING",
        )
        .bind(user_id)
        .bind(slot)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    let has_invite: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM invites WHERE user_id = $1)")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    if !has_invite {
        let code = account::fresh_invite();
        sqlx::query("INSERT INTO invites (code, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(code)
            .bind(user_id)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

pub async fn load_energy(tx: &mut Tx<'_>, user_id: Uuid) -> Result<EnergyState, ApiError> {
    let row = sqlx::query("SELECT amount, updated_at FROM energy WHERE user_id = $1 FOR UPDATE")
        .bind(user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(db)?;
    let amount: i32 = row.try_get("amount").map_err(db)?;
    let updated_at: DateTime<Utc> = row.try_get("updated_at").map_err(db)?;
    Ok(EnergyState::new(amount.max(0) as u32, updated_at.timestamp()))
}

pub async fn save_energy(tx: &mut Tx<'_>, user_id: Uuid, state: EnergyState) -> Result<(), ApiError> {
    let updated_at = DateTime::<Utc>::from_timestamp(state.as_of, 0).unwrap_or_else(Utc::now);
    sqlx::query("UPDATE energy SET amount = $2, updated_at = $3 WHERE user_id = $1")
        .bind(user_id)
        .bind(state.amount as i32)
        .bind(updated_at)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

pub async fn load_receipt(tx: &mut Tx<'_>, user_id: Uuid, key: &str) -> Result<Option<Value>, ApiError> {
    let value: Option<Value> = sqlx::query_scalar(
        "SELECT result FROM mutation_receipts WHERE user_id = $1 AND idempotency_key = $2",
    )
    .bind(user_id)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(value)
}

pub async fn save_receipt(tx: &mut Tx<'_>, user_id: Uuid, key: &str, result: &Value) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO mutation_receipts (user_id, idempotency_key, result) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, idempotency_key) DO NOTHING",
    )
    .bind(user_id)
    .bind(key)
    .bind(result)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(())
}

pub async fn track(tx: &mut Tx<'_>, user_id: Uuid, name: &str, props: Value) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO analytics_events (user_id, name, props) VALUES ($1, $2, $3)")
        .bind(user_id)
        .bind(name)
        .bind(props)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

pub async fn profile_json(tx: &mut Tx<'_>, user_id: Uuid) -> Result<Value, ApiError> {
    let row = sqlx::query(
        "SELECT p.nickname, p.avatar_card_id, p.privacy::text AS privacy, p.locale, \
                p.reduce_motion, p.notify_daily, p.notify_review, p.analytics_consent, \
                p.streak_count, p.streak_last_date, p.is_guest, u.role::text AS role \
         FROM profiles p JOIN users u ON u.id = p.user_id \
         WHERE p.user_id = $1 AND u.deleted_at IS NULL",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?
    .ok_or(ApiError::NotFound)?;
    let email: Option<String> = sqlx::query_scalar(
        "SELECT email FROM auth_identities WHERE user_id = $1 AND provider = 'email' AND email IS NOT NULL LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let invite: Option<String> = sqlx::query_scalar("SELECT code FROM invites WHERE user_id = $1 LIMIT 1")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db)?;
    let coins = balance(tx, user_id, "coins").await?;
    let shards = balance(tx, user_id, "shards").await?;
    let streak_last: Option<chrono::NaiveDate> = row.try_get("streak_last_date").map_err(db)?;
    Ok(json!({
        "id": user_id,
        "role": row.try_get::<String, _>("role").map_err(db)?,
        "nickname": row.try_get::<String, _>("nickname").map_err(db)?,
        "avatar_card_id": row.try_get::<Option<Uuid>, _>("avatar_card_id").map_err(db)?,
        "privacy": row.try_get::<String, _>("privacy").map_err(db)?,
        "locale": row.try_get::<String, _>("locale").map_err(db)?,
        "reduce_motion": row.try_get::<bool, _>("reduce_motion").map_err(db)?,
        "notify_daily": row.try_get::<bool, _>("notify_daily").map_err(db)?,
        "notify_review": row.try_get::<bool, _>("notify_review").map_err(db)?,
        "analytics_consent": row.try_get::<bool, _>("analytics_consent").map_err(db)?,
        "streak_count": row.try_get::<i32, _>("streak_count").map_err(db)?,
        "streak_last_date": streak_last,
        "is_guest": row.try_get::<bool, _>("is_guest").map_err(db)?,
        "email": email,
        "invite_code": invite,
        "coins": coins,
        "shards": shards,
    }))
}

pub async fn save_mastery(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    card_id: Uuid,
    card: &heart_domain::MasteryCard,
    cfg: &heart_domain::Config,
    today: chrono::NaiveDate,
    last_result: Option<bool>,
) -> Result<(), ApiError> {
    let prior = sqlx::query(
        "SELECT c.mastery::text AS mastery, a.genre_id \
         FROM cards c JOIN artworks a ON a.id = c.artwork_id \
         WHERE c.id = $1 AND c.user_id = $2",
    )
    .bind(card_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    let (before, genre_id) = match prior {
        Some(row) => (
            engine::parse_level(&row.try_get::<String, _>("mastery").map_err(db)?),
            row.try_get::<Option<Uuid>, _>("genre_id").map_err(db)?,
        ),
        None => (card.level, None),
    };
    let due = card.due_day.and_then(engine::date_from_day);
    let last = card.last_credit_day.and_then(engine::date_from_day);
    let interval = interval_days(card, cfg);
    sqlx::query(
        "UPDATE cards SET mastery = $3::mastery_level, correct_days = $4, formats_mask = $5, \
         last_correct_on = $6, next_review_on = $7, interval_days = $8, read_encyclopedia = $9 \
         WHERE id = $1 AND user_id = $2",
    )
    .bind(card_id)
    .bind(user_id)
    .bind(engine::level_name(card.level))
    .bind(card.credited_days as i32)
    .bind(engine::pack_mask(card))
    .bind(last)
    .bind(due)
    .bind(interval)
    .bind(card.read_encyclopedia)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    if let Some(due_on) = due {
        sqlx::query(
            "INSERT INTO review_schedule (user_id, card_id, interval_days, due_on, last_result) \
             VALUES ($1, $2, $3, $4, $5) \
             ON CONFLICT (user_id, card_id) DO UPDATE SET \
               interval_days = EXCLUDED.interval_days, due_on = EXCLUDED.due_on, \
               last_result = COALESCE(EXCLUDED.last_result, review_schedule.last_result)",
        )
        .bind(user_id)
        .bind(card_id)
        .bind(interval.max(1))
        .bind(due_on)
        .bind(last_result)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    }
    let gain = heart_domain::mastery_xp_gain(before, card.level, cfg);
    if let Some(genre_id) = genre_id {
        if gain > 0 {
            knowledge::award_knowledge(
                tx,
                user_id,
                genre_id,
                gain,
                &format!("knowledge:mastery:{user_id}:{card_id}:{}", engine::level_name(card.level)),
            )
            .await?;
        }
    }
    let _ = today;
    Ok(())
}

pub(crate) fn media_url(path: &str) -> String {
    format!("/media/{}", path.trim_start_matches('/'))
}

pub(crate) fn year_label(start: Option<i32>, end: Option<i32>) -> Option<String> {
    match (start, end) {
        (Some(start), Some(end)) if start != end => Some(format!("{start}–{end}")),
        (Some(start), _) => Some(start.to_string()),
        (None, Some(end)) => Some(end.to_string()),
        (None, None) => None,
    }
}
