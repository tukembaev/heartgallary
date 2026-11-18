//! Pure game-domain rules for Heart Gallery.
//!
//! Callers pass state in and get state out. This crate does not open a
//! database, listen on a socket, or read the clock itself: `now` and `today`
//! are arguments. Random draws go through [`rng::DomainRng`], so tests can
//! pin a seed.
//!
//! # Modules
//!
//! - [`config`] — versioned economy tables (`load_config_from_str`)
//! - [`ledger`] — coin and shard journal
//! - [`energy`] — regeneration, spend, and free practice
//! - [`packs`] — genre, daily, trail, and onboarding packs, and pity
//! - [`craft`] — shard crafting, including the legendary knowledge gate
//! - [`answer`] — title and author normalization and fuzzy match
//! - [`questions`] — style, older/younger, odd-one-out, daily sequence
//! - [`rewards`] — quiz coins, streaks, and the fast-answer curve
//! - [`mastery`] — levels and the 1/3/7/21 day spacing schedule
//! - [`museum`] — showcase bonuses and the +25% coin cap
//! - [`paths`] — style-path gates, section shape, and attempt scoring
//! - [`unlocks`] — catalog baskets for lessons, exams, and milestones
//! - [`access`] — teaser, basic, and full artwork access
//! - [`points`] — collection points and offer-price fairness
//! - [`knowledge`] — style knowledge levels and mastery XP
//! - [`calibrate`] — Monte Carlo style thresholds
//! - [`melt`] — dismantle extras and melt them into an unowned card
//! - [`rng`] — injectable RNG
//! - [`difficulty`] — easier / steady / harder
//! - [`rarity`] — common / rare / epic / legendary
//! - [`error`] — [`DomainError`]

#![forbid(unsafe_code)]

pub mod access;
pub mod answer;
pub mod calibrate;
pub mod config;
pub mod craft;
pub mod difficulty;
pub mod energy;
pub mod error;
pub mod knowledge;
pub mod ledger;
pub mod mastery;
pub mod melt;
pub mod museum;
pub mod packs;
pub mod paths;
pub mod points;
pub mod questions;
pub mod rarity;
pub mod rewards;
pub mod rng;
pub mod unlocks;

pub use access::{depth_level, resolve_access, Access, AccessGrant, AccessQuery, AccessReason, AccessTier};
pub use answer::{match_answer, normalize, AnswerVerdict};
pub use calibrate::{calibrate, Calibration, StyleCard, CALIBRATION_SEED};
pub use config::{load_config_from_str, Config};
pub use craft::{can_craft, CraftCheck};
pub use difficulty::Difficulty;
pub use energy::{energy_at, try_spend, try_spend_cost, EnergySpend, EnergyState};
pub use error::DomainError;
pub use knowledge::{level_for, mastery_xp_for, mastery_xp_gain, reference_xp};
pub use ledger::{balance, post, Currency, LedgerEntry, PostOutcome};
pub use mastery::{apply_mastery, AnswerFormat, MasteryCard, MasteryEvent, MasteryLevel};
pub use melt::{
    dismantle_copies, dismantle_extras, dismantle_stacks, extra_copies, legendary_craft_requirement, melt,
    melt_with_rng, CardStack, Dismantle, MeltOutcome, MeltPick, MeltRecipe, StackChange,
};
pub use museum::{resolve_showcase, BonusKind, BonusUsage, ShowcaseBonuses, ShowcaseSlot};
pub use packs::{open_pack, DrawnCard, PackKind, PackOpen, PityState, PoolCard};
pub use paths::completion_reward;
pub use points::{
    collection_points, expected_point_price, expected_points_per_pack, max_single_card_points, offer_price_is_fair,
    offer_unit_price, points_for, threshold_beats_single_card,
};
pub use questions::{
    build_daily, build_odd_one_out, build_older_younger, build_style_question, difficulty_hint,
};
pub use rarity::Rarity;
pub use rewards::{
    author_title_bonus, daily_painting_reward, farm_factor, is_famous, is_fast_answer, onboarding_coins, quiz_coins,
    scale_coins, settle_quiz,
};
pub use rng::{DomainRng, ScriptedRng, SplitMix64};
