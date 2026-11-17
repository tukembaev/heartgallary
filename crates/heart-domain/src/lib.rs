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
//! - [`packs`] — genre, daily, trail, and onboarding packs, pity, and hunts
//! - [`craft`] — shard crafting, including the legendary knowledge gate
//! - [`answer`] — title and author normalization and fuzzy match
//! - [`questions`] — style, older/younger, odd-one-out, daily sequence
//! - [`rewards`] — quiz coins, streaks, swipe shards, fast-answer curve
//! - [`mastery`] — levels and the 1/3/7/21 day spacing schedule
//! - [`museum`] — showcase bonuses and the +25% coin cap
//! - [`paths`] — style-path gates, section shape, and attempt scoring
//! - [`unlocks`] — catalog baskets for lessons, exams, and milestones
//! - [`rng`] — injectable RNG
//! - [`difficulty`] — easier / steady / harder
//! - [`rarity`] — common / rare / epic / legendary
//! - [`error`] — [`DomainError`]

#![forbid(unsafe_code)]

pub mod answer;
pub mod config;
pub mod craft;
pub mod difficulty;
pub mod energy;
pub mod error;
pub mod ledger;
pub mod mastery;
pub mod museum;
pub mod packs;
pub mod paths;
pub mod questions;
pub mod unlocks;
pub mod rarity;
pub mod rewards;
pub mod rng;

pub use answer::{match_answer, normalize, AnswerVerdict};
pub use config::{load_config_from_str, Config};
pub use craft::{can_craft, CraftCheck};
pub use difficulty::Difficulty;
pub use energy::{energy_at, try_spend, try_spend_cost, EnergySpend, EnergyState};
pub use error::DomainError;
pub use ledger::{balance, post, Currency, LedgerEntry, PostOutcome};
pub use mastery::{apply_mastery, AnswerFormat, MasteryCard, MasteryEvent, MasteryLevel};
pub use museum::{resolve_showcase, BonusKind, BonusUsage, ShowcaseBonuses, ShowcaseSlot};
pub use packs::{
    hunt_hit_chance_percent, open_pack, DrawnCard, HuntReport, HuntTarget, PackKind, PackOpen,
    PityState, PoolCard,
};
pub use questions::{
    build_daily, build_odd_one_out, build_older_younger, build_style_question, difficulty_hint,
};
pub use rarity::Rarity;
pub use rewards::{
    author_title_bonus, daily_painting_reward, farm_factor, is_famous, is_fast_answer,
    onboarding_coins, quiz_coins, scale_coins, settle_quiz, swipe_exploration,
};
pub use rng::{DomainRng, ScriptedRng, SplitMix64};
