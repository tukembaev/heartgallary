//! How much of one artwork a player may see.
//!
//! The caller supplies ownership, whether the style is open, the player's
//! knowledge level, and any grant already earned. This module does not read
//! a catalog or a profile.

use crate::config::Config;
use crate::rarity::Rarity;

/// Why an artwork was placed in a depth basket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessGrant {
    Baseline,
    Node,
    Exam,
    PathFinal,
}

/// What the client is allowed to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessTier {
    Teaser,
    Basic,
    Full,
}

/// Which rule produced [`Access::tier`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessReason {
    OwnsCard,
    StyleClosed,
    BaselineGrant,
    NodeCredited,
    ExamCredited,
    PathCompleted,
    KnowledgeDepth,
    BelowDepth,
}

/// Resolved tier for one (player, artwork).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    pub tier: AccessTier,
    pub reason: AccessReason,
}

/// Inputs for [`resolve_access`]. `knowledge_level` is 1–10, or 0 when the
/// player has no knowledge record for the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessQuery {
    pub style_open: bool,
    pub owns_card: bool,
    pub knowledge_level: u8,
    pub depth_level: u8,
    pub grant: Option<AccessGrant>,
    pub node_credited: bool,
    pub path_completed: bool,
}

/// Depth required to open an artwork from knowledge alone.
///
/// An artwork override wins when it is `Some`. Otherwise the level comes from
/// `access.depth_by_rarity`. Rarity keys stay `epic` (the UI may label that
/// tier mythical).
pub fn depth_level(artwork_override: Option<u8>, rarity: Rarity, cfg: &Config) -> u8 {
    if let Some(level) = artwork_override {
        return level;
    }
    let configured = cfg.access.depth_by_rarity.get(rarity);
    u8::try_from(configured).unwrap_or(u8::MAX)
}

/// Pure access tier.
///
/// Owned cards are full even when the style is closed. A closed style with
/// no copy is a teaser. An open style is full when a baseline grant applies,
/// a node or exam grant has been credited, a path-final grant has a completed
/// path, or knowledge has reached the artwork's depth. Otherwise it is basic.
pub fn resolve_access(query: AccessQuery) -> Access {
    if query.owns_card {
        return Access {
            tier: AccessTier::Full,
            reason: AccessReason::OwnsCard,
        };
    }
    if !query.style_open {
        return Access {
            tier: AccessTier::Teaser,
            reason: AccessReason::StyleClosed,
        };
    }
    if let Some(reason) = granted(&query) {
        return Access {
            tier: AccessTier::Full,
            reason,
        };
    }
    if query.knowledge_level >= query.depth_level {
        return Access {
            tier: AccessTier::Full,
            reason: AccessReason::KnowledgeDepth,
        };
    }
    Access {
        tier: AccessTier::Basic,
        reason: AccessReason::BelowDepth,
    }
}

fn granted(query: &AccessQuery) -> Option<AccessReason> {
    match query.grant {
        Some(AccessGrant::Baseline) => Some(AccessReason::BaselineGrant),
        Some(AccessGrant::Node) if query.node_credited => Some(AccessReason::NodeCredited),
        Some(AccessGrant::Exam) if query.node_credited => Some(AccessReason::ExamCredited),
        Some(AccessGrant::PathFinal) if query.path_completed => Some(AccessReason::PathCompleted),
        _ => None,
    }
}
