//! Collection points. A card scores once: extra copies add nothing.
//!
//! Pack odds supply the expected points of a genre pack. Offer prices are
//! fair when a rarity's coin price per point is at least that pack's
//! expected point price. No ledger is written here.

use std::collections::HashSet;

use crate::config::Config;
use crate::rarity::Rarity;

/// Points configured for one rarity.
pub fn points_for(rarity: Rarity, cfg: &Config) -> u32 {
    cfg.points.by_rarity.get(rarity)
}

/// Points of unique owned cards. The first copy of an id counts; a later
/// copy of the same id adds 0 even if the rarity differs.
pub fn collection_points<'a, I>(cards: I, cfg: &Config) -> u32
where
    I: IntoIterator<Item = (&'a str, Rarity)>,
{
    let mut seen = HashSet::new();
    let mut total = 0u32;
    for (id, rarity) in cards {
        if seen.insert(id) {
            total = total.saturating_add(points_for(rarity, cfg));
        }
    }
    total
}

/// Highest point value among `rarities`. Empty input is 0.
pub fn max_single_card_points(rarities: impl IntoIterator<Item = Rarity>, cfg: &Config) -> u32 {
    rarities
        .into_iter()
        .map(|rarity| points_for(rarity, cfg))
        .max()
        .unwrap_or(0)
}

/// A collection threshold a single card can already meet is not usable.
/// True when `max_single_card_points < threshold`.
pub fn threshold_beats_single_card(threshold: u32, max_single_card_points: u32) -> bool {
    max_single_card_points < threshold
}

/// Odds-weighted points of one card, times `packs.genre_size`.
///
/// Pity is not part of this figure. A zero weight total yields 0.
pub fn expected_points_per_pack(cfg: &Config) -> f64 {
    let total = cfg.odds.total();
    if total == 0 || cfg.packs.genre_size == 0 {
        return 0.0;
    }
    let per_card: f64 = Rarity::ALL
        .into_iter()
        .map(|rarity| {
            let weight = f64::from(cfg.odds.get(rarity)) / total as f64;
            weight * f64::from(points_for(rarity, cfg))
        })
        .sum();
    per_card * f64::from(cfg.packs.genre_size)
}

/// `packs.genre_cost / expected_points_per_pack`.
///
/// Zero expected points yields infinity, so a fairness check fails closed.
pub fn expected_point_price(cfg: &Config) -> f64 {
    let points = expected_points_per_pack(cfg);
    if points <= 0.0 {
        f64::INFINITY
    } else {
        f64::from(cfg.packs.genre_cost) / points
    }
}

/// `offers.prices[rarity] / points[rarity]`, if the rarity scores at least 1.
pub fn offer_unit_price(rarity: Rarity, cfg: &Config) -> Option<f64> {
    let points = points_for(rarity, cfg);
    if points == 0 {
        None
    } else {
        Some(f64::from(cfg.offers.prices.get(rarity)) / f64::from(points))
    }
}

/// Startup check: `price_of_rarity / points_of_rarity >= expected_point_price`.
///
/// False when the rarity has no points or the pack's expected points are 0.
pub fn offer_price_is_fair(rarity: Rarity, cfg: &Config) -> bool {
    match offer_unit_price(rarity, cfg) {
        Some(unit) if expected_point_price(cfg).is_finite() => unit >= expected_point_price(cfg),
        _ => false,
    }
}
