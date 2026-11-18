//! Monte Carlo threshold for one style's card pool.
//!
//! The budget is `style.coin_price` spent as whole genre packs
//! (`coin_price / packs.genre_cost` packs). Each trial opens that many packs
//! with [`crate::open_pack`], so epic and legendary pity are the real pack
//! rules. Points count each newly drawn card once.
//!
//! The draw stream is [`CALIBRATION_SEED`]. The same pool and config always
//! produce the same threshold.

use std::collections::HashSet;

use crate::config::Config;
use crate::error::DomainError;
use crate::packs::{open_pack, PackKind, PityState, PoolCard};
use crate::points::{self, points_for};
use crate::rarity::Rarity;
use crate::rng::SplitMix64;

/// SplitMix64 seed for style calibration.
pub const CALIBRATION_SEED: u64 = 0x4341_4C49_4252_4154;

/// One card in the style being calibrated. The caller does not pass a genre:
/// every card is dealt as part of this style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleCard {
    pub id: String,
    pub rarity: Rarity,
}

impl StyleCard {
    pub fn new(id: impl Into<String>, rarity: Rarity) -> Self {
        Self {
            id: id.into(),
            rarity,
        }
    }
}

/// Result of [`calibrate`].
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// Points a player must reach. May sit one above the best single card.
    pub threshold: u32,
    /// Fraction of trials whose points are at least `threshold`.
    pub pass_chance: f64,
    pub mean_points: f64,
    pub pool_size: u32,
    /// Points of the unique cards in the pool.
    pub pool_points: u32,
    /// Coins actually opened: whole packs that fit in `style.coin_price`.
    pub budget_coins: u32,
    /// `pass_chance` lies inside the configured viable window.
    pub gamble_viable: bool,
}

/// Percentile threshold for `pool` under the configured trial budget.
///
/// An empty pool is [`DomainError::EmptyPool`]. A style that cannot fill a
/// pity guarantee returns [`DomainError::RarityUnavailable`], because the
/// draw is the real pack opener.
pub fn calibrate(pool: &[StyleCard], cfg: &Config) -> Result<Calibration, DomainError> {
    if pool.is_empty() {
        return Err(DomainError::EmptyPool);
    }
    let pack_cost = cfg.packs.genre_cost;
    if pack_cost == 0 {
        return Err(DomainError::ConfigInvalid(
            "packs.genre_cost must be at least 1".to_string(),
        ));
    }
    let trials = cfg.points.calibration.trials;
    if trials == 0 {
        return Err(DomainError::ConfigInvalid(
            "points.calibration.trials must be at least 1".to_string(),
        ));
    }

    let pack_count = cfg.style.coin_price / pack_cost;
    let budget_coins = pack_count.saturating_mul(pack_cost);
    let (pool_points, max_single) = pool_score(pool, cfg);
    let pack_pool: Vec<PoolCard> = pool
        .iter()
        .map(|card| PoolCard::new(card.id.clone(), STYLE_GENRE, card.rarity))
        .collect();

    let mut rng = SplitMix64::seed_from_u64(CALIBRATION_SEED);
    let mut samples = Vec::with_capacity(trials as usize);
    for _ in 0..trials {
        samples.push(trial_points(&pack_pool, pack_count, &mut rng, cfg)?);
    }

    let mean_points = samples.iter().map(|points| f64::from(*points)).sum::<f64>() / f64::from(trials);
    samples.sort_unstable();
    let raw = samples[percentile_index(samples.len(), cfg.points.calibration.percentile)];

    // A single card must not close the threshold by itself. When the raw
    // percentile is at or below the best card in the pool, lift the threshold
    // to that card's points plus one, but only if the pool's total points can
    // actually reach the lifted bar. A pool that cannot is returned with the
    // raw percentile and `gamble_viable = false`.
    let mut threshold = raw;
    let mut pool_cannot_lift = false;
    if !points::threshold_beats_single_card(raw, max_single) {
        let lifted = max_single.saturating_add(1);
        if pool_points >= lifted {
            threshold = lifted;
        } else {
            pool_cannot_lift = true;
        }
    }

    let hits = samples.iter().filter(|points| **points >= threshold).count();
    let pass_chance = hits as f64 / f64::from(trials);
    let window = &cfg.points.calibration;
    let gamble_viable = !pool_cannot_lift
        && pass_chance >= window.viable_min
        && pass_chance <= window.viable_max;

    Ok(Calibration {
        threshold,
        pass_chance,
        mean_points,
        pool_size: u32::try_from(pool.len()).unwrap_or(u32::MAX),
        pool_points,
        budget_coins,
        gamble_viable,
    })
}

const STYLE_GENRE: &str = "style";

fn pool_score(pool: &[StyleCard], cfg: &Config) -> (u32, u32) {
    let mut seen = HashSet::new();
    let mut pool_points = 0u32;
    let mut max_single = 0u32;
    for card in pool {
        let points = points_for(card.rarity, cfg);
        max_single = max_single.max(points);
        if seen.insert(card.id.as_str()) {
            pool_points = pool_points.saturating_add(points);
        }
    }
    (pool_points, max_single)
}

fn trial_points(
    pool: &[PoolCard],
    pack_count: u32,
    rng: &mut SplitMix64,
    cfg: &Config,
) -> Result<u32, DomainError> {
    let mut owned = HashSet::new();
    let mut pity = PityState::default();
    let mut points = 0u32;
    for _ in 0..pack_count {
        let opened = open_pack(
            pool,
            &owned,
            pity,
            Some(STYLE_GENRE),
            rng,
            cfg,
            &PackKind::Genre,
        )?;
        for card in &opened.cards {
            if card.is_new {
                owned.insert(card.card_id.clone());
                points = points.saturating_add(points_for(card.rarity, cfg));
            }
        }
        pity = opened.pity;
    }
    Ok(points)
}

/// Nearest-rank index. `ceil(percentile / 100 * n) - 1`, clamped.
fn percentile_index(len: usize, percentile: u32) -> usize {
    if len == 0 {
        return 0;
    }
    let pct = u64::from(percentile.min(100));
    let rank = (pct * len as u64 + 99) / 100;
    (rank.max(1) as usize - 1).min(len - 1)
}
