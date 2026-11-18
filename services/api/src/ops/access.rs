//! What one player may see of each artwork. The rules live in `heart-domain`.

use std::collections::{HashMap, HashSet};

use heart_domain::{depth_level, resolve_access, AccessGrant, AccessQuery, AccessReason, AccessTier};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

use super::knowledge;
use crate::engine;
use crate::error::{db, ApiError};

#[derive(Debug, Clone)]
struct StoredGrant {
    grant: AccessGrant,
    node_credited: bool,
    path_completed: bool,
}

/// Facts loaded once per request and reused for every card on the page.
pub struct PlayerAccess {
    opened: HashSet<Uuid>,
    levels: HashMap<Uuid, u8>,
    owned: HashSet<Uuid>,
    owned_genres: HashSet<Uuid>,
    grants: HashMap<Uuid, StoredGrant>,
}

impl PlayerAccess {
    pub fn anonymous() -> Self {
        Self {
            opened: HashSet::new(),
            levels: HashMap::new(),
            owned: HashSet::new(),
            owned_genres: HashSet::new(),
            grants: HashMap::new(),
        }
    }
}

/// One catalog row the resolver needs. `depth_level` is the artwork override.
pub struct ArtRef {
    pub id: Uuid,
    pub genre_id: Option<Uuid>,
    pub genre_slug: Option<String>,
    pub rarity: String,
    pub depth_level: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub tier: AccessTier,
    pub reason: AccessReason,
    pub style: Option<String>,
    pub required_level: u8,
    pub current_level: u8,
    pub hint: Option<&'static str>,
}

impl Resolved {
    pub fn is_teaser(&self) -> bool {
        self.tier == AccessTier::Teaser
    }

    pub fn is_full(&self) -> bool {
        self.tier == AccessTier::Full
    }

    pub fn json(&self) -> Value {
        json!({
            "tier": tier_name(self.tier),
            "reason": reason_name(self.reason),
            "style": self.style,
            "required_level": self.required_level,
            "current_level": self.current_level,
            "hint": self.hint,
        })
    }
}

pub async fn load_player(
    conn: &mut sqlx::PgConnection,
    user_id: Uuid,
    cfg: &heart_domain::Config,
) -> Result<PlayerAccess, ApiError> {
    let opened_rows: Vec<Uuid> = sqlx::query_scalar("SELECT genre_id FROM user_styles WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let published = knowledge::published_xp_by_genre(conn, cfg).await?;
    let knowledge_rows = sqlx::query("SELECT genre_id, xp FROM style_knowledge WHERE user_id = $1")
        .bind(user_id)
        .fetch_all(&mut *conn)
        .await
        .map_err(db)?;
    let mut levels = HashMap::new();
    for row in knowledge_rows {
        let genre: Uuid = row.try_get("genre_id").map_err(db)?;
        let xp: i32 = row.try_get("xp").map_err(db)?;
        let reference = published.get(&genre).copied().unwrap_or(0);
        levels.insert(genre, knowledge::level_of(Some(xp), reference, cfg));
    }
    let owned_rows = sqlx::query(
        "SELECT c.artwork_id, a.genre_id \
         FROM cards c JOIN artworks a ON a.id = c.artwork_id \
         WHERE c.user_id = $1 AND c.count >= 1",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut owned = HashSet::new();
    let mut owned_genres = HashSet::new();
    for row in owned_rows {
        owned.insert(row.try_get::<Uuid, _>("artwork_id").map_err(db)?);
        if let Some(genre) = row.try_get::<Option<Uuid>, _>("genre_id").map_err(db)? {
            owned_genres.insert(genre);
        }
    }
    let completed: Vec<Uuid> = sqlx::query_scalar(
        "SELECT sp.id FROM style_paths sp \
         WHERE sp.published AND sp.genre_id IS NOT NULL \
           AND EXISTS ( \
             SELECT 1 FROM path_nodes n JOIN path_sections s ON s.id = n.section_id \
             WHERE s.path_id = sp.id AND n.kind = 'exam' \
           ) \
           AND NOT EXISTS ( \
             SELECT 1 FROM path_nodes n JOIN path_sections s ON s.id = n.section_id \
             WHERE s.path_id = sp.id AND n.kind = 'exam' \
               AND NOT EXISTS ( \
                 SELECT 1 FROM path_node_progress p \
                 WHERE p.node_id = n.id AND p.user_id = $1 AND p.state = 'credited' \
               ) \
           )",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let completed: HashSet<Uuid> = completed.into_iter().collect();
    let grant_rows = sqlx::query(
        "SELECT g.artwork_id, g.source_kind, g.path_id, \
                COALESCE(p.state = 'credited', false) AS node_credited \
         FROM unlock_grants g \
         LEFT JOIN path_node_progress p ON p.node_id = g.node_id AND p.user_id = $1 \
         WHERE g.source_kind IN ('baseline', 'node', 'exam', 'path_final')",
    )
    .bind(user_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let mut grants = HashMap::new();
    for row in grant_rows {
        let source: String = row.try_get("source_kind").map_err(db)?;
        let Some(grant) = parse_grant(&source) else {
            continue;
        };
        let path_id: Option<Uuid> = row.try_get("path_id").map_err(db)?;
        let artwork_id: Uuid = row.try_get("artwork_id").map_err(db)?;
        grants.insert(
            artwork_id,
            StoredGrant {
                grant,
                node_credited: row.try_get("node_credited").map_err(db)?,
                path_completed: path_id.is_some_and(|id| completed.contains(&id)),
            },
        );
    }
    Ok(PlayerAccess {
        opened: opened_rows.into_iter().collect(),
        levels,
        owned,
        owned_genres,
        grants,
    })
}

pub fn tier_for(player: &PlayerAccess, art: &ArtRef, cfg: &heart_domain::Config) -> Resolved {
    let rarity = engine::parse_rarity(&art.rarity);
    let required = depth_level(depth_override(art.depth_level), rarity, cfg);
    let style_open = art.genre_id.is_some_and(|id| player.opened.contains(&id));
    let stored = player.grants.get(&art.id);
    let access = resolve_access(AccessQuery {
        style_open,
        owns_card: player.owned.contains(&art.id),
        knowledge_level: art.genre_id.and_then(|id| player.levels.get(&id).copied()).unwrap_or(0),
        depth_level: required,
        grant: stored.map(|item| item.grant),
        node_credited: stored.is_some_and(|item| item.node_credited),
        path_completed: stored.is_some_and(|item| item.path_completed),
    });
    let owns_style = art.genre_id.is_some_and(|id| player.owned_genres.contains(&id));
    let hint = match access.tier {
        AccessTier::Teaser if art.genre_id.is_none() || owns_style => Some("find_in_packs"),
        AccessTier::Teaser => Some("style_closed"),
        AccessTier::Basic => Some("depth_locked"),
        AccessTier::Full => None,
    };
    Resolved {
        tier: access.tier,
        reason: access.reason,
        style: art.genre_slug.clone(),
        required_level: required,
        current_level: art.genre_id.and_then(|id| player.levels.get(&id).copied()).unwrap_or(0),
        hint,
    }
}

pub fn tiers_for(player: &PlayerAccess, arts: &[ArtRef], cfg: &heart_domain::Config) -> HashMap<Uuid, Resolved> {
    arts.iter().map(|art| (art.id, tier_for(player, art, cfg))).collect()
}

fn depth_override(level: Option<i32>) -> Option<u8> {
    level.and_then(|value| u8::try_from(value).ok()).filter(|value| (1..=10).contains(value))
}

fn parse_grant(source: &str) -> Option<AccessGrant> {
    match source {
        "baseline" => Some(AccessGrant::Baseline),
        "node" => Some(AccessGrant::Node),
        "exam" => Some(AccessGrant::Exam),
        "path_final" => Some(AccessGrant::PathFinal),
        _ => None,
    }
}

fn tier_name(tier: AccessTier) -> &'static str {
    match tier {
        AccessTier::Teaser => "teaser",
        AccessTier::Basic => "basic",
        AccessTier::Full => "full",
    }
}

fn reason_name(reason: AccessReason) -> &'static str {
    match reason {
        AccessReason::OwnsCard => "owns_card",
        AccessReason::StyleClosed => "style_closed",
        AccessReason::BaselineGrant => "baseline_grant",
        AccessReason::NodeCredited => "node_credited",
        AccessReason::ExamCredited => "exam_credited",
        AccessReason::PathCompleted => "path_completed",
        AccessReason::KnowledgeDepth => "knowledge_depth",
        AccessReason::BelowDepth => "below_depth",
    }
}
