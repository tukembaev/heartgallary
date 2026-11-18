use axum::http::HeaderMap;
use chrono::{Duration, Utc};
use serde_json::{json, Value};
use sqlx::{Column, Row};
use uuid::Uuid;

use super::{ensure_shell, lock_user, post_ledger, profile_json, track, Tx};
use crate::cookie;
use crate::engine::{self, card_from_row};
use crate::error::{db, ApiError};
use crate::mail;
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct SessionUser {
    pub id: Uuid,
    pub role: String,
}

pub async fn require_user(state: &AppState, headers: &HeaderMap) -> Result<SessionUser, ApiError> {
    maybe_user(state, headers).await?.ok_or(ApiError::Unauthorized)
}

pub async fn maybe_user(state: &AppState, headers: &HeaderMap) -> Result<Option<SessionUser>, ApiError> {
    let Some(token) = cookie::read_session(headers) else {
        return Ok(None);
    };
    let Some(user_id) = cookie::unseal(&state.session_secret, &token) else {
        return Err(ApiError::Unauthorized);
    };
    let row = sqlx::query(
        "SELECT role::text AS role, deleted_at IS NOT NULL AS gone FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::Unauthorized);
    };
    let gone: bool = row.try_get("gone").map_err(db)?;
    if gone {
        return Err(ApiError::Unauthorized);
    }
    Ok(Some(SessionUser {
        id: user_id,
        role: row.try_get("role").map_err(db)?,
    }))
}

pub fn require_admin(user: &SessionUser) -> Result<(), ApiError> {
    if user.role == "admin" {
        Ok(())
    } else {
        Err(ApiError::Forbidden)
    }
}

pub async fn create_guest(state: &AppState) -> Result<(Value, String), ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let user_id = Uuid::new_v4();
    let mut nickname = fresh_guest_nick();
    for _ in 0..5 {
        let inserted = sqlx::query("INSERT INTO users (id, role) VALUES ($1, 'player')")
            .bind(user_id)
            .execute(&mut *tx)
            .await;
        if inserted.is_err() {
            return Err(ApiError::Internal("could not create user".into()));
        }
        let profile = sqlx::query(
            "INSERT INTO profiles (user_id, nickname, is_guest) VALUES ($1, $2, true)",
        )
        .bind(user_id)
        .bind(&nickname)
        .execute(&mut *tx)
        .await;
        match profile {
            Ok(_) => break,
            Err(sqlx::Error::Database(err)) if err.code().as_deref() == Some("23505") => {
                nickname = fresh_guest_nick();
                sqlx::query("DELETE FROM users WHERE id = $1")
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(db)?;
                continue;
            }
            Err(err) => return Err(db(err)),
        }
    }
    let max_energy = state.config.energy.max as i32;
    sqlx::query("INSERT INTO energy (user_id, amount, updated_at) VALUES ($1, $2, now())")
        .bind(user_id)
        .bind(max_energy)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query(
        "INSERT INTO pity_counters (user_id, packs_since_epic, packs_since_legend) VALUES ($1, 0, 0)",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    for slot in 1..=5 {
        sqlx::query("INSERT INTO museum_slots (user_id, slot) VALUES ($1, $2)")
            .bind(user_id)
            .bind(slot)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    sqlx::query("INSERT INTO invites (code, user_id) VALUES ($1, $2)")
        .bind(fresh_invite())
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    track(&mut tx, user_id, "guest_start", json!({})).await?;
    let profile = profile_json(&mut tx, user_id).await?;
    tx.commit().await.map_err(db)?;
    let token = cookie::seal(&state.session_secret, user_id);
    Ok((profile, cookie::set_header(&token)))
}

pub async fn send_magic(state: &AppState, user: &SessionUser, email: &str) -> Result<Value, ApiError> {
    let email = clean_email(email)?;
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let hash = cookie::sha256_hex(&token);
    let expires = Utc::now() + Duration::minutes(20);
    sqlx::query(
        "INSERT INTO magic_links (token_hash, user_id, email, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(&hash)
    .bind(user.id)
    .bind(&email)
    .bind(expires)
    .execute(&state.pool)
    .await
    .map_err(db)?;
    mail::send_magic_link(&state.smtp_host, state.smtp_port, &email, &token).await;
    Ok(json!({"ok": true, "email": email}))
}

pub async fn verify_token(state: &AppState, token: &str) -> Result<(Value, String), ApiError> {
    let token = token.trim();
    if token.is_empty() || token.len() > 200 {
        return Err(ApiError::bad("invalid token"));
    }
    let hash = cookie::sha256_hex(token);
    let mut tx = state.pool.begin().await.map_err(db)?;
    let row = sqlx::query(
        "SELECT user_id, email, expires_at, used_at FROM magic_links WHERE token_hash = $1 FOR UPDATE",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let Some(row) = row else {
        return Err(ApiError::bad("invalid token"));
    };
    let link_user: Uuid = row.try_get("user_id").map_err(db)?;
    let email: String = row.try_get("email").map_err(db)?;
    let expires: chrono::DateTime<Utc> = row.try_get("expires_at").map_err(db)?;
    let used: Option<chrono::DateTime<Utc>> = row.try_get("used_at").map_err(db)?;
    let user_id = if used.is_some() {
        owner_of_email(&mut tx, &email).await?.unwrap_or(link_user)
    } else {
        if expires < Utc::now() {
            return Err(ApiError::bad("token expired"));
        }
        let resolved = attach_or_merge(&mut tx, state, link_user, &email).await?;
        sqlx::query("UPDATE magic_links SET used_at = now() WHERE token_hash = $1")
            .bind(&hash)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
        resolved
    };
    let profile = profile_json(&mut tx, user_id).await?;
    tx.commit().await.map_err(db)?;
    let sealed = cookie::seal(&state.session_secret, user_id);
    Ok((profile, cookie::set_header(&sealed)))
}

async fn attach_or_merge(tx: &mut Tx<'_>, state: &AppState, link_user: Uuid, email: &str) -> Result<Uuid, ApiError> {
    let owner = owner_of_email(tx, email).await?;
    match owner {
        Some(survivor) if survivor != link_user => {
            merge_into(tx, state, link_user, survivor).await?;
            Ok(survivor)
        }
        Some(same) => {
            sqlx::query("UPDATE profiles SET is_guest = false WHERE user_id = $1")
                .bind(same)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            Ok(same)
        }
        None => {
            sqlx::query(
                "INSERT INTO auth_identities (id, user_id, provider, email) VALUES ($1, $2, 'email', $3)",
            )
            .bind(Uuid::new_v4())
            .bind(link_user)
            .bind(email)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
            sqlx::query("UPDATE profiles SET is_guest = false WHERE user_id = $1")
                .bind(link_user)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            Ok(link_user)
        }
    }
}

async fn owner_of_email(tx: &mut Tx<'_>, email: &str) -> Result<Option<Uuid>, ApiError> {
    let id = sqlx::query_scalar(
        "SELECT user_id FROM auth_identities WHERE provider = 'email' AND lower(email) = lower($1) LIMIT 1",
    )
    .bind(email)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db)?;
    Ok(id)
}

async fn merge_into(tx: &mut Tx<'_>, state: &AppState, donor: Uuid, survivor: Uuid) -> Result<(), ApiError> {
    let gone: bool = sqlx::query_scalar(
        "SELECT deleted_at IS NOT NULL FROM users WHERE id = $1",
    )
    .bind(donor)
    .fetch_one(&mut **tx)
    .await
    .map_err(db)?;
    if gone {
        return Ok(());
    }
    let (first, second) = if donor < survivor { (donor, survivor) } else { (survivor, donor) };
    lock_user(tx, first).await?;
    lock_user(tx, second).await?;
    ensure_shell(tx, survivor, state.config.energy.max as i32).await?;
    ensure_shell(tx, donor, state.config.energy.max as i32).await?;

    let now = Utc::now().timestamp();
    let donor_energy = super::load_energy(tx, donor).await?;
    let survivor_energy = super::load_energy(tx, survivor).await?;
    let donor_now = engine::refreshed(donor_energy, now, &state.config);
    let survivor_now = engine::refreshed(survivor_energy, now, &state.config);
    let kept = if donor_now.amount > survivor_now.amount {
        donor_now
    } else if survivor_now.amount > donor_now.amount {
        survivor_now
    } else if donor_now.as_of <= survivor_now.as_of {
        donor_now
    } else {
        survivor_now
    };
    super::save_energy(tx, survivor, kept).await?;

    let sums = sqlx::query(
        "SELECT currency::text AS currency, COALESCE(SUM(amount), 0)::bigint AS total \
         FROM ledger WHERE user_id = $1 GROUP BY currency",
    )
    .bind(donor)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    for row in sums {
        let currency: String = row.try_get("currency").map_err(db)?;
        let total: i64 = row.try_get("total").map_err(db)?;
        if total == 0 {
            continue;
        }
        post_ledger(
            tx,
            survivor,
            &currency,
            total,
            "transfer",
            &format!("merge:{donor}:{survivor}:{currency}"),
            json!({"from": donor}),
        )
        .await?;
        post_ledger(
            tx,
            donor,
            &currency,
            -total,
            "transfer",
            &format!("merge-out:{donor}:{survivor}:{currency}"),
            json!({"to": survivor}),
        )
        .await?;
    }

    merge_cards(tx, state, donor, survivor).await?;
    merge_progress(tx, donor, survivor).await?;
    sqlx::query(
        "UPDATE pity_counters AS s SET \
           packs_since_epic = GREATEST(s.packs_since_epic, d.packs_since_epic), \
           packs_since_legend = GREATEST(s.packs_since_legend, d.packs_since_legend) \
         FROM pity_counters d WHERE s.user_id = $1 AND d.user_id = $2",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;

    let anon = format!("merged-{}", &donor.simple().to_string()[..8]);
    sqlx::query("UPDATE users SET deleted_at = now() WHERE id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("UPDATE profiles SET nickname = $2, is_guest = true WHERE user_id = $1")
        .bind(donor)
        .bind(anon)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM auth_identities WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("UPDATE profiles SET is_guest = false WHERE user_id = $1")
        .bind(survivor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

async fn merge_cards(tx: &mut Tx<'_>, state: &AppState, donor: Uuid, survivor: Uuid) -> Result<(), ApiError> {
    let rows = sqlx::query(
        "SELECT id, artwork_id, count, rarity::text AS rarity, mastery::text AS mastery, \
                correct_days, formats_mask, last_correct_on, next_review_on, interval_days, read_encyclopedia \
         FROM cards WHERE user_id = $1",
    )
    .bind(donor)
    .fetch_all(&mut **tx)
    .await
    .map_err(db)?;
    for row in rows {
        let donor_card: Uuid = row.try_get("id").map_err(db)?;
        let artwork: Uuid = row.try_get("artwork_id").map_err(db)?;
        let existing = sqlx::query(
            "SELECT id, count, mastery::text AS mastery, correct_days, formats_mask, \
                    last_correct_on, next_review_on, read_encyclopedia \
             FROM cards WHERE user_id = $1 AND artwork_id = $2",
        )
        .bind(survivor)
        .bind(artwork)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db)?;
        if existing.is_none() {
            sqlx::query("UPDATE cards SET user_id = $2 WHERE id = $1")
                .bind(donor_card)
                .bind(survivor)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            sqlx::query("UPDATE review_schedule SET user_id = $2 WHERE card_id = $1")
                .bind(donor_card)
                .bind(survivor)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            sqlx::query("UPDATE museum_slots SET card_id = NULL WHERE user_id = $1 AND card_id = $2")
                .bind(donor)
                .bind(donor_card)
                .execute(&mut **tx)
                .await
                .map_err(db)?;
            continue;
        }
        let existing = existing.unwrap();
        let survivor_card: Uuid = existing.try_get("id").map_err(db)?;
        let donor_state = card_from_row(
            &row.try_get::<String, _>("mastery").map_err(db)?,
            row.try_get("correct_days").map_err(db)?,
            row.try_get("formats_mask").map_err(db)?,
            row.try_get("last_correct_on").map_err(db)?,
            row.try_get("next_review_on").map_err(db)?,
            row.try_get("read_encyclopedia").map_err(db)?,
        );
        let survivor_state = card_from_row(
            &existing.try_get::<String, _>("mastery").map_err(db)?,
            existing.try_get("correct_days").map_err(db)?,
            existing.try_get("formats_mask").map_err(db)?,
            existing.try_get("last_correct_on").map_err(db)?,
            existing.try_get("next_review_on").map_err(db)?,
            existing.try_get("read_encyclopedia").map_err(db)?,
        );
        let mut kept = prefer_card(donor_state, survivor_state);
        if let Some(day) = kept.last_credit_day.and_then(engine::date_from_day) {
            kept = engine::advance_mastery(
                kept,
                engine::review(heart_domain::AnswerFormat::Genre, kept.typed_author, kept.typed_title),
                day,
                &state.config,
            );
        } else if kept.read_encyclopedia {
            kept = engine::advance_mastery(kept, heart_domain::MasteryEvent::ReadEncyclopedia, engine::today(), &state.config);
        }
        let donor_count: i32 = row.try_get("count").map_err(db)?;
        let survivor_count: i32 = existing.try_get("count").map_err(db)?;
        super::save_mastery(tx, survivor, survivor_card, &kept, &state.config, engine::today(), None).await?;
        sqlx::query("UPDATE cards SET count = $2 WHERE id = $1")
            .bind(survivor_card)
            .bind(donor_count.saturating_add(survivor_count))
            .execute(&mut **tx)
            .await
            .map_err(db)?;
        sqlx::query("DELETE FROM cards WHERE id = $1")
            .bind(donor_card)
            .execute(&mut **tx)
            .await
            .map_err(db)?;
    }
    Ok(())
}

fn prefer_card(a: heart_domain::MasteryCard, b: heart_domain::MasteryCard) -> heart_domain::MasteryCard {
    let rank = |level: heart_domain::MasteryLevel| match level {
        heart_domain::MasteryLevel::Seen => 0,
        heart_domain::MasteryLevel::Recognized => 1,
        heart_domain::MasteryLevel::Known => 2,
        heart_domain::MasteryLevel::Master => 3,
    };
    let a_wins = rank(a.level) > rank(b.level)
        || (rank(a.level) == rank(b.level) && a.credited_days >= b.credited_days);
    let (mut win, lose) = if a_wins { (a, b) } else { (b, a) };
    win.other_format |= lose.other_format;
    win.typed_author |= lose.typed_author;
    win.typed_title |= lose.typed_title;
    win.read_encyclopedia |= lose.read_encyclopedia;
    win.credited_days = win.credited_days.max(lose.credited_days);
    if lose.last_credit_day > win.last_credit_day {
        win.last_credit_day = lose.last_credit_day;
    }
    win
}

async fn merge_progress(tx: &mut Tx<'_>, donor: Uuid, survivor: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO user_styles (user_id, genre_id, opened_via, opened_at) \
         SELECT $1, genre_id, opened_via, opened_at FROM user_styles WHERE user_id = $2 \
         ON CONFLICT (user_id, genre_id) DO UPDATE SET \
           opened_at = LEAST(user_styles.opened_at, EXCLUDED.opened_at), \
           opened_via = CASE WHEN EXCLUDED.opened_at < user_styles.opened_at \
             THEN EXCLUDED.opened_via ELSE user_styles.opened_via END",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO style_knowledge (user_id, genre_id, xp) \
         SELECT $1, genre_id, xp FROM style_knowledge WHERE user_id = $2 \
         ON CONFLICT (user_id, genre_id) DO UPDATE SET xp = GREATEST(style_knowledge.xp, EXCLUDED.xp)",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO path_node_progress (user_id, node_id, state, best_stars, idempotency_key, updated_at) \
         SELECT $1, node_id, state, best_stars, idempotency_key, updated_at FROM path_node_progress WHERE user_id = $2 \
         ON CONFLICT (user_id, node_id) DO UPDATE SET \
           state = CASE WHEN path_node_progress.state = 'credited' OR EXCLUDED.state = 'credited' \
             THEN 'credited' ELSE path_node_progress.state END, \
           best_stars = GREATEST(path_node_progress.best_stars, EXCLUDED.best_stars)",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO path_xp (user_id, path_id, xp) \
         SELECT $1, path_id, xp FROM path_xp WHERE user_id = $2 \
         ON CONFLICT (user_id, path_id) DO UPDATE SET xp = GREATEST(path_xp.xp, EXCLUDED.xp)",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "INSERT INTO path_reward_claims (user_id, tier_id, idempotency_key, claimed_at) \
         SELECT $1, tier_id, idempotency_key, claimed_at FROM path_reward_claims WHERE user_id = $2 \
         ON CONFLICT (user_id, tier_id) DO NOTHING",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query(
        "UPDATE path_completion_claims d SET user_id = $1 \
         WHERE d.user_id = $2 AND NOT EXISTS ( \
           SELECT 1 FROM path_completion_claims s WHERE s.user_id = $1 AND s.path_id = d.path_id \
         )",
    )
    .bind(survivor)
    .bind(donor)
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    sqlx::query("DELETE FROM path_completion_claims WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("UPDATE artwork_notes SET user_id = $1 WHERE user_id = $2")
        .bind(survivor)
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM user_styles WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM style_knowledge WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM path_node_progress WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM path_xp WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM path_reward_claims WHERE user_id = $1")
        .bind(donor)
        .execute(&mut **tx)
        .await
        .map_err(db)?;
    Ok(())
}

pub async fn show_me(state: &AppState, user: &SessionUser) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    ensure_shell(&mut tx, user.id, state.config.energy.max as i32).await?;
    let profile = profile_json(&mut tx, user.id).await?;
    tx.commit().await.map_err(db)?;
    Ok(profile)
}

pub async fn patch_me(state: &AppState, user: &SessionUser, body: &Value) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    lock_user(&mut tx, user.id).await?;
    if let Some(nickname) = body.get("nickname").and_then(|v| v.as_str()) {
        engine::nickname_allowed(nickname).map_err(ApiError::bad)?;
        sqlx::query("UPDATE profiles SET nickname = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(nickname.trim())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(privacy) = body.get("privacy").and_then(|v| v.as_str()) {
        if !matches!(privacy, "public" | "friends" | "private") {
            return Err(ApiError::bad("privacy must be public, friends, or private"));
        }
        sqlx::query("UPDATE profiles SET privacy = $2::museum_privacy WHERE user_id = $1")
            .bind(user.id)
            .bind(privacy)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(locale) = body.get("locale").and_then(|v| v.as_str()) {
        if locale.chars().count() > 16 || locale.is_empty() {
            return Err(ApiError::bad("invalid locale"));
        }
        sqlx::query("UPDATE profiles SET locale = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(locale)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(value) = body.get("reduce_motion").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE profiles SET reduce_motion = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(value)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(value) = body.get("notify_daily").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE profiles SET notify_daily = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(value)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(value) = body.get("notify_review").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE profiles SET notify_review = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(value)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if let Some(value) = body.get("analytics_consent").and_then(|v| v.as_bool()) {
        sqlx::query("UPDATE profiles SET analytics_consent = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(value)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    if body.get("avatar_card_id").is_some() {
        let card = match &body["avatar_card_id"] {
            Value::Null => None,
            Value::String(raw) => Some(Uuid::parse_str(raw).map_err(|_| ApiError::bad("avatar_card_id"))?),
            _ => return Err(ApiError::bad("avatar_card_id")),
        };
        if let Some(card_id) = card {
            let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM cards WHERE id = $1")
                .bind(card_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db)?;
            if owner != Some(user.id) {
                return Err(ApiError::bad("avatar must be one of your cards"));
            }
        }
        sqlx::query("UPDATE profiles SET avatar_card_id = $2 WHERE user_id = $1")
            .bind(user.id)
            .bind(card)
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    let profile = profile_json(&mut tx, user.id).await?;
    tx.commit().await.map_err(db)?;
    Ok(profile)
}

pub async fn delete_me(state: &AppState, user: &SessionUser) -> Result<(), ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let nickname = format!("deleted-{}", &user.id.simple().to_string()[..8]);
    sqlx::query("UPDATE users SET deleted_at = now() WHERE id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query("UPDATE profiles SET nickname = $2 WHERE user_id = $1")
        .bind(user.id)
        .bind(nickname)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM auth_identities WHERE user_id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    sqlx::query("DELETE FROM magic_links WHERE user_id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    Ok(())
}

pub async fn export_me(state: &AppState, user: &SessionUser) -> Result<Value, ApiError> {
    let mut tx = state.pool.begin().await.map_err(db)?;
    let profile = profile_json(&mut tx, user.id).await?;
    let cards = cards_json(&mut tx, user.id).await?;
    let ledger = rows_json(
        &mut tx,
        "SELECT id, currency::text AS currency, amount, reason, idempotency_key, created_at \
         FROM ledger WHERE user_id = $1 ORDER BY created_at",
        user.id,
    )
    .await?;
    let styles = rows_json(
        &mut tx,
        "SELECT g.slug, us.opened_via, us.opened_at FROM user_styles us \
         JOIN genres g ON g.id = us.genre_id WHERE us.user_id = $1 ORDER BY us.opened_at",
        user.id,
    )
    .await?;
    let knowledge = rows_json(
        &mut tx,
        "SELECT g.slug, sk.xp FROM style_knowledge sk JOIN genres g ON g.id = sk.genre_id \
         WHERE sk.user_id = $1 ORDER BY g.slug",
        user.id,
    )
    .await?;
    let notes = rows_json(
        &mut tx,
        "SELECT id, artwork_id, kind, x, y, body, created_at, updated_at \
         FROM artwork_notes WHERE user_id = $1 ORDER BY created_at",
        user.id,
    )
    .await?;
    let museum = rows_json(
        &mut tx,
        "SELECT slot, card_id FROM museum_slots WHERE user_id = $1 ORDER BY slot",
        user.id,
    )
    .await?;
    tx.commit().await.map_err(db)?;
    Ok(json!({
        "profile": profile,
        "cards": cards,
        "ledger": ledger,
        "styles": styles,
        "knowledge": knowledge,
        "notes": notes,
        "museum": museum,
    }))
}

async fn cards_json(tx: &mut Tx<'_>, user_id: Uuid) -> Result<Value, ApiError> {
    rows_json(
        tx,
        "SELECT id, artwork_id, count, rarity::text AS rarity, mastery::text AS mastery, \
                correct_days, last_correct_on, next_review_on, acquired_at \
         FROM cards WHERE user_id = $1 ORDER BY acquired_at",
        user_id,
    )
    .await
}

async fn rows_json(tx: &mut Tx<'_>, sql: &'static str, user_id: Uuid) -> Result<Value, ApiError> {
    let rows = sqlx::query(sql)
        .bind(user_id)
        .fetch_all(&mut **tx)
        .await
        .map_err(db)?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let mut object = serde_json::Map::new();
        for column in row.columns() {
            let name = column.name();
            let value = json_value(&row, name)?;
            object.insert(name.to_string(), value);
        }
        out.push(Value::Object(object));
    }
    Ok(Value::Array(out))
}

fn json_value(row: &sqlx::postgres::PgRow, name: &str) -> Result<Value, ApiError> {
    use sqlx::types::Json;
    if let Ok(value) = row.try_get::<Uuid, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<Option<Uuid>, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<String, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<Option<String>, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<i32, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<i64, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<bool, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<chrono::NaiveDate, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<Option<chrono::NaiveDate>, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(value) = row.try_get::<chrono::DateTime<Utc>, _>(name) {
        return Ok(json!(value));
    }
    if let Ok(Json(value)) = row.try_get::<Json<Value>, _>(name) {
        return Ok(value);
    }
    Err(ApiError::Internal(format!("could not export column {name}")))
}

pub(crate) fn fresh_invite() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mixed = Uuid::new_v4().as_u128();
    (0..8)
        .map(|index| {
            let shift = (index * 5) % 120;
            ALPHABET[((mixed >> shift) as usize) % ALPHABET.len()] as char
        })
        .collect()
}

fn fresh_guest_nick() -> String {
    let hex = Uuid::new_v4().simple().to_string();
    format!("guest-{}", &hex[..8])
}

fn clean_email(raw: &str) -> Result<String, ApiError> {
    let email = raw.trim().to_lowercase();
    if email.len() < 3
        || email.len() > 200
        || email.contains([' ', '\n', '\r', '\t'])
        || email.matches('@').count() != 1
    {
        return Err(ApiError::bad("invalid email"));
    }
    let (name, host) = email.split_once('@').unwrap();
    if name.is_empty() || !host.contains('.') {
        return Err(ApiError::bad("invalid email"));
    }
    Ok(email)
}
