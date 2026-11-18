//! Style knowledge. Experience is added here and nowhere else, and a repeated
//! idempotency key does not add it twice.

use std::collections::HashMap;

use heart_domain::paths::NodeKind;
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

use super::{post_ledger, Tx};
use crate::error::{db, ApiError};

/// Adds `xp` to the genre. A second call with the same key is a no-op.
/// Zero experience, or a key that was already posted, writes nothing.
pub async fn award_knowledge(
    tx: &mut Tx<'_>,
    user_id: Uuid,
    genre_id: Uuid,
    xp: u32,
    key: &str,
) -> Result<bool, ApiError> {
    if xp == 0 || key.is_empty() {
        return Ok(false);
    }
    let inserted = post_ledger(
        tx,
        user_id,
        "coins",
        0,
        "knowledge",
        key,
        json!({"genre_id": genre_id, "xp": xp}),
    )
    .await?;
    if !inserted {
        return Ok(false);
    }
    sqlx::query(
        "INSERT INTO style_knowledge (user_id, genre_id, xp) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, genre_id) DO UPDATE SET xp = style_knowledge.xp + EXCLUDED.xp",
    )
    .bind(user_id)
    .bind(genre_id)
    .bind(i32::try_from(xp).unwrap_or(i32::MAX))
    .execute(&mut **tx)
    .await
    .map_err(db)?;
    Ok(true)
}

/// Sum of configured node XP on the published path of each genre.
pub async fn published_xp_by_genre(
    conn: &mut sqlx::PgConnection,
    cfg: &heart_domain::Config,
) -> Result<HashMap<Uuid, u32>, ApiError> {
    let rows = sqlx::query(
        "SELECT sp.genre_id, n.kind, COUNT(*)::bigint AS nodes \
         FROM style_paths sp \
         JOIN path_sections s ON s.path_id = sp.id \
         JOIN path_nodes n ON n.section_id = s.id \
         WHERE sp.published AND sp.genre_id IS NOT NULL \
         GROUP BY sp.genre_id, n.kind",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut totals = HashMap::new();
    for row in rows {
        let genre: Uuid = row.try_get("genre_id").map_err(db)?;
        let kind: String = row.try_get("kind").map_err(db)?;
        let nodes: i64 = row.try_get("nodes").map_err(db)?;
        let each = NodeKind::parse(&kind).economy(&cfg.paths).xp;
        let entry = totals.entry(genre).or_insert(0u32);
        *entry = entry.saturating_add(each.saturating_mul(u32::try_from(nodes.max(0)).unwrap_or(0)));
    }
    Ok(totals)
}

/// `None` is no knowledge row: level 0. A stored total uses the reference curve.
pub fn level_of(xp: Option<i32>, published_node_xp: u32, cfg: &heart_domain::Config) -> u8 {
    let Some(xp) = xp else {
        return 0;
    };
    heart_domain::level_for(
        u32::try_from(xp.max(0)).unwrap_or(0),
        heart_domain::reference_xp(published_node_xp, cfg),
        cfg,
    )
}

/// XP where `level` begins, and the XP required to reach the next level.
///
/// Both ends come from [`heart_domain::reference_xp`] of the published path's
/// node sum and from [`heart_domain::level_for`] on the loaded fractions.
/// A published sum of 0 still uses `min_reference_xp` through that helper.
/// Level 10 ends on the level-10 threshold. Level 0, a missing knowledge row,
/// uses the level-1 span so the bar has a denominator.
pub fn level_span(level: u8, published_node_xp: u32, cfg: &heart_domain::Config) -> (u32, u32) {
    let reference = heart_domain::reference_xp(published_node_xp, cfg);
    let current = if level == 0 { 1 } else { level.min(10) };
    let start = xp_for_level(current, reference, cfg);
    let end = if current >= 10 {
        start
    } else {
        xp_for_level(current + 1, reference, cfg)
    };
    (start, end)
}

/// Smallest XP at which [`heart_domain::level_for`] reports `level`.
fn xp_for_level(level: u8, reference: u32, cfg: &heart_domain::Config) -> u32 {
    if level <= 1 {
        return 0;
    }
    let mut high = span_ceiling(reference, cfg);
    if heart_domain::level_for(high, reference, cfg) < level {
        return high;
    }
    let mut low = 0u32;
    while low < high {
        let mid = low + (high - low) / 2;
        if heart_domain::level_for(mid, reference, cfg) >= level {
            high = mid;
        } else {
            low = mid.saturating_add(1);
        }
    }
    high
}

fn span_ceiling(reference: u32, cfg: &heart_domain::Config) -> u32 {
    let fraction = cfg
        .knowledge
        .level_fractions
        .iter()
        .copied()
        .filter(|value| value.is_finite() && *value > 0.0)
        .fold(0.0_f64, f64::max);
    if fraction == 0.0 {
        return 0;
    }
    let need = fraction * f64::from(reference);
    if !need.is_finite() || need >= f64::from(u32::MAX) {
        return u32::MAX;
    }
    (need.ceil() as u32).saturating_add(2)
}
