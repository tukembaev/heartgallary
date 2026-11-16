//! Pack opening. Every slot resolves to a real card: a new copy, or shards
//! when the player already owns it. The caller charges `coin_cost`; this
//! function does not touch the ledger.

use std::collections::HashSet;

use crate::config::Config;
use crate::error::DomainError;
use crate::rarity::Rarity;
use crate::rng::DomainRng;

/// A catalog card that can be dealt. Rarity is the card's own rarity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolCard {
    pub id: String,
    pub genre: String,
    pub rarity: Rarity,
}

impl PoolCard {
    pub fn new(id: impl Into<String>, genre: impl Into<String>, rarity: Rarity) -> Self {
        Self {
            id: id.into(),
            genre: genre.into(),
            rarity,
        }
    }
}

/// Pack-level pity. Counters move by one per pack, not per card.
///
/// `packs_since_epic` counts packs since the last epic-or-better card.
/// A legendary resets both counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PityState {
    pub packs_since_epic: u32,
    pub packs_since_legend: u32,
}

/// One active hunt. `progress` is how many genre packs of this card's genre
/// have missed it. When progress has reached the rarity's pity length, the
/// next genre pack includes the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuntTarget {
    pub card_id: String,
    pub progress: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackKind {
    /// `genre_size` cards, costs `genre_cost`. Hunt weights and hunt pity apply.
    Genre,
    /// Same draw rules as [`PackKind::Genre`], including cost, pity, and hunts.
    /// Onboarding grants the coins separately; the caller still spends them here.
    Onboarding,
    /// `daily_gift_size` cards, no coin cost, no hunt progress.
    DailyGift,
    /// One specific card plus `trail_extra_cards` random cards. No coin cost.
    Trail { guaranteed_card_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawnCard {
    pub card_id: String,
    pub rarity: Rarity,
    /// False when the player already owned the card, or already drew it in this pack.
    pub is_new: bool,
    /// Shards granted instead of a new copy. Zero when `is_new`.
    pub shards: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HuntReport {
    pub card_id: String,
    /// Chance this pack would include the target, computed before the draw.
    pub chance_percent: f64,
    pub progress: u32,
    pub completed: bool,
    /// False for non-genre packs and for targets outside the opened genre.
    pub applies: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PackOpen {
    pub cards: Vec<DrawnCard>,
    /// Coins the caller should charge. Zero for the daily gift and the trail pack.
    pub coin_cost: u32,
    pub pity: PityState,
    /// Hunts that are still active. A completed target is removed so the slot frees.
    pub hunts: Vec<HuntTarget>,
    pub hunt_reports: Vec<HuntReport>,
}

/// Approximate percent chance (0–100) that a hunt target appears in this pack.
///
/// Weight model, not a fitted constant. The UI can show this number as-is or
/// rounded to one decimal.
///
/// 1. If `progress >= hunt.pity[rarity]`, this genre pack is guaranteed to
///    include the target, so the chance is 100.
/// 2. Otherwise each of the `pack_size` cards is an independent draw:
///    - the rarity roll uses `odds` as weights;
///    - inside the target's rarity, every active hunt (including the target)
///      has weight `hunt.weight`, and every other card of that rarity has weight 1;
///    - `p_card = P(rarity) * target_weight / total_weight_in_that_rarity`;
///    - `p_pack = 1 - (1 - p_card) ^ pack_size`.
/// 3. The returned value is `p_pack * 100`.
///
/// Epic/legend pity swaps and without-replacement depletion are left out of
/// the approximation. A target that is not in `genre_cards` is 0.
pub fn hunt_hit_chance_percent(
    target_id: &str,
    rarity: Rarity,
    genre_cards: &[PoolCard],
    hunts: &[HuntTarget],
    progress: u32,
    pack_size: u32,
    cfg: &Config,
) -> f64 {
    if !genre_cards.iter().any(|card| card.id == target_id) {
        return 0.0;
    }
    if progress >= cfg.hunt_pity_packs(rarity) {
        return 100.0;
    }
    let odds_total = cfg.odds.total();
    if odds_total == 0 || pack_size == 0 {
        return 0.0;
    }
    let mut total_weight = 0u32;
    let mut target_weight = 0u32;
    for card in genre_cards.iter().filter(|card| card.rarity == rarity) {
        let weight = if hunts.iter().any(|hunt| hunt.card_id == card.id) {
            cfg.hunt.weight
        } else {
            1
        };
        total_weight = total_weight.saturating_add(weight);
        if card.id == target_id {
            target_weight = weight;
        }
    }
    if total_weight == 0 || target_weight == 0 {
        return 0.0;
    }
    let p_rarity = f64::from(cfg.rarity_weight(rarity)) / odds_total as f64;
    let p_card = p_rarity * (f64::from(target_weight) / f64::from(total_weight));
    let p_pack = 1.0 - (1.0 - p_card).powi(pack_size as i32);
    (p_pack * 100.0).clamp(0.0, 100.0)
}

/// Open one pack.
///
/// `owned_ids` is not modified. A duplicate (already owned, or drawn twice in
/// this pack) grants shards from the duplicate table and is flagged `is_new:
/// false`.
///
/// Pity: when `packs_since_epic + 1 >= epic_every` the pack contains at least
/// one epic-or-better card; when `packs_since_legend + 1 >= legend_every` it
/// contains a legendary. The matching counter then resets, otherwise each
/// grows by one pack. A legendary is epic-or-better, so it resets both.
///
/// Hunt pity is separate. Each genre pack that misses a target adds 1 to that
/// target's `progress`. When `progress` is already at the rarity's hunt pity
/// length, this pack includes the target and the hunt completes. Daily gifts
/// and trail packs do not move hunt progress; they do move epic and legend pity.
///
/// Guarantees are never dropped to keep the nominal size. If fixed cards
/// already fill the pack and pity still needs a rarity, one extra card is
/// appended. A pity rarity is drawn from the genre when possible, otherwise
/// from the rest of the catalog. If the catalog has no such card, this returns
/// [`DomainError::RarityUnavailable`] instead of an empty slot.
#[allow(clippy::too_many_arguments)]
pub fn open_pack(
    pool: &[PoolCard],
    owned_ids: &HashSet<String>,
    pity: PityState,
    hunts: &[HuntTarget],
    genre_filter: Option<&str>,
    rng: &mut impl DomainRng,
    cfg: &Config,
    kind: &PackKind,
) -> Result<PackOpen, DomainError> {
    if hunts.len() > 3 {
        return Err(DomainError::TooManyHunts);
    }
    let mut seen_hunts = HashSet::new();
    for hunt in hunts {
        if hunt.card_id.is_empty() || !seen_hunts.insert(hunt.card_id.as_str()) {
            return Err(DomainError::DuplicateHuntTarget(hunt.card_id.clone()));
        }
    }

    let (size, coin_cost, hunt_enabled, require_genre) = match kind {
        PackKind::Genre => (cfg.packs.genre_size, cfg.packs.genre_cost, true, true),
        PackKind::Onboarding => (cfg.packs.genre_size, cfg.packs.genre_cost, true, true),
        PackKind::DailyGift => (cfg.packs.daily_gift_size, 0, false, false),
        PackKind::Trail { .. } => (1 + cfg.packs.trail_extra_cards, 0, false, false),
    };
    if require_genre && genre_filter.is_none() {
        return Err(DomainError::GenreRequired);
    }
    if pool.is_empty() {
        return Err(DomainError::EmptyPool);
    }

    let candidate_idx: Vec<usize> = match genre_filter {
        Some(genre) => pool
            .iter()
            .enumerate()
            .filter(|(_, card)| card.genre == genre)
            .map(|(index, _)| index)
            .collect(),
        None => (0..pool.len()).collect(),
    };
    if candidate_idx.is_empty() {
        return Err(match genre_filter {
            Some(genre) => DomainError::EmptyGenre(genre.to_string()),
            None => DomainError::EmptyPool,
        });
    }
    if hunt_enabled {
        for hunt in hunts {
            if !pool.iter().any(|card| card.id == hunt.card_id) {
                return Err(DomainError::UnknownCard(hunt.card_id.clone()));
            }
        }
    }

    let mut forced: Vec<usize> = Vec::new();
    if let PackKind::Trail { guaranteed_card_id } = kind {
        let index = pool
            .iter()
            .position(|card| &card.id == guaranteed_card_id)
            .ok_or_else(|| DomainError::UnknownCard(guaranteed_card_id.clone()))?;
        forced.push(index);
    }
    if hunt_enabled {
        for hunt in hunts {
            let Some(index) = pool.iter().position(|card| card.id == hunt.card_id) else {
                continue;
            };
            let in_genre = genre_filter
                .map(|genre| pool[index].genre == genre)
                .unwrap_or(true);
            let due = hunt.progress >= cfg.hunt_pity_packs(pool[index].rarity);
            if in_genre && due && !forced.contains(&index) {
                forced.push(index);
            }
        }
    }

    let mut slots: Vec<Slot> = forced
        .iter()
        .copied()
        .map(|index| Slot {
            rarity: pool[index].rarity,
            pity_forced: false,
            fixed: Some(index),
        })
        .collect();
    let random_count = (size as usize).saturating_sub(slots.len());
    for _ in 0..random_count {
        slots.push(Slot {
            rarity: roll_rarity(rng, cfg),
            pity_forced: false,
            fixed: None,
        });
    }

    let random_start = forced.len();
    if pity_due(pity.packs_since_legend, cfg.pity.legend_every)
        && !slots.iter().any(|slot| slot.rarity == Rarity::Legendary)
    {
        force_rarity(&mut slots, random_start, Rarity::Legendary);
    }
    if pity_due(pity.packs_since_epic, cfg.pity.epic_every)
        && !slots.iter().any(|slot| slot.rarity.is_epic_or_better())
    {
        force_rarity(&mut slots, random_start, Rarity::Epic);
    }

    let mut used = Vec::new();
    let mut chosen = Vec::with_capacity(slots.len());
    for slot in &slots {
        let index = if let Some(fixed) = slot.fixed {
            fixed
        } else {
            pick_index(
                pool,
                &candidate_idx,
                &used,
                slot,
                hunts,
                cfg.hunt.weight,
                hunt_enabled,
                rng,
            )?
        };
        if !used.contains(&index) {
            used.push(index);
        }
        chosen.push(index);
    }
    if chosen.is_empty() {
        return Err(DomainError::EmptyPool);
    }

    let mut seen_new: Vec<&str> = Vec::new();
    let mut cards = Vec::with_capacity(chosen.len());
    for index in chosen {
        let card = &pool[index];
        let already = owned_ids.contains(&card.id) || seen_new.iter().any(|id| *id == card.id);
        if !already {
            seen_new.push(card.id.as_str());
        }
        cards.push(DrawnCard {
            card_id: card.id.clone(),
            rarity: card.rarity,
            is_new: !already,
            shards: if already {
                cfg.duplicate_shards(card.rarity)
            } else {
                0
            },
        });
    }

    let pity_out = PityState {
        packs_since_legend: if cards.iter().any(|card| card.rarity == Rarity::Legendary) {
            0
        } else {
            pity.packs_since_legend.saturating_add(1)
        },
        packs_since_epic: if cards.iter().any(|card| card.rarity.is_epic_or_better()) {
            0
        } else {
            pity.packs_since_epic.saturating_add(1)
        },
    };

    let genre_owned: Vec<PoolCard> = if hunts.is_empty() {
        Vec::new()
    } else {
        candidate_idx.iter().map(|index| pool[*index].clone()).collect()
    };
    let (hunts_out, hunt_reports) = advance_hunts(
        pool,
        hunts,
        &cards,
        &genre_owned,
        genre_filter,
        size,
        hunt_enabled,
        cfg,
    );

    Ok(PackOpen {
        cards,
        coin_cost,
        pity: pity_out,
        hunts: hunts_out,
        hunt_reports,
    })
}

fn pity_due(since: u32, every: u32) -> bool {
    since.saturating_add(1) >= every
}

struct Slot {
    rarity: Rarity,
    pity_forced: bool,
    fixed: Option<usize>,
}

fn roll_rarity(rng: &mut impl DomainRng, cfg: &Config) -> Rarity {
    let weights = [
        cfg.odds.common,
        cfg.odds.rare,
        cfg.odds.epic,
        cfg.odds.legendary,
    ];
    match pick_weighted(rng, &weights) {
        0 => Rarity::Common,
        1 => Rarity::Rare,
        2 => Rarity::Epic,
        _ => Rarity::Legendary,
    }
}

fn pick_weighted(rng: &mut impl DomainRng, weights: &[u32]) -> usize {
    let total = weights.iter().fold(0u32, |acc, weight| acc.saturating_add(*weight));
    if total == 0 {
        return 0;
    }
    let mut roll = rng.below(total);
    for (index, weight) in weights.iter().enumerate() {
        if roll < *weight {
            return index;
        }
        roll -= *weight;
    }
    weights.len().saturating_sub(1)
}

/// Replace the latest lowest random slot, or append when every slot is fixed.
fn force_rarity(slots: &mut Vec<Slot>, random_start: usize, needed: Rarity) {
    let Some(index) = preferred_replace_index(slots, random_start, needed) else {
        slots.push(Slot {
            rarity: needed,
            pity_forced: true,
            fixed: None,
        });
        return;
    };
    slots[index].rarity = needed;
    slots[index].pity_forced = true;
}

fn preferred_replace_index(slots: &[Slot], random_start: usize, needed: Rarity) -> Option<usize> {
    let mut best: Option<(u8, usize)> = None;
    for (index, slot) in slots.iter().enumerate().skip(random_start) {
        if slot.fixed.is_some() {
            continue;
        }
        let rank = match (needed, slot.rarity) {
            (Rarity::Legendary, Rarity::Common) => 0,
            (Rarity::Legendary, Rarity::Rare) => 1,
            (Rarity::Legendary, Rarity::Epic) => 2,
            (Rarity::Legendary, Rarity::Legendary) => continue,
            (Rarity::Epic, Rarity::Common) => 0,
            (Rarity::Epic, Rarity::Rare) => 1,
            (Rarity::Epic, _) => continue,
            _ => continue,
        };
        let replace = match best {
            None => true,
            Some((best_rank, best_index)) => {
                rank < best_rank || (rank == best_rank && index > best_index)
            }
        };
        if replace {
            best = Some((rank, index));
        }
    }
    best.map(|(_, index)| index)
}

fn pick_index(
    pool: &[PoolCard],
    candidate_idx: &[usize],
    used: &[usize],
    slot: &Slot,
    hunts: &[HuntTarget],
    hunt_weight: u32,
    hunt_enabled: bool,
    rng: &mut impl DomainRng,
) -> Result<usize, DomainError> {
    if let Some(index) = weighted_subset(
        pool,
        candidate_idx,
        used,
        slot.rarity,
        true,
        hunts,
        hunt_weight,
        hunt_enabled,
        rng,
    ) {
        return Ok(index);
    }
    if let Some(index) = weighted_subset(
        pool,
        candidate_idx,
        used,
        slot.rarity,
        false,
        hunts,
        hunt_weight,
        hunt_enabled,
        rng,
    ) {
        return Ok(index);
    }
    if slot.pity_forced {
        let anywhere: Vec<usize> = (0..pool.len()).collect();
        if let Some(index) = weighted_subset(
            pool,
            &anywhere,
            used,
            slot.rarity,
            false,
            hunts,
            hunt_weight,
            false,
            rng,
        ) {
            return Ok(index);
        }
        return Err(DomainError::RarityUnavailable { rarity: slot.rarity });
    }
    let unused: Vec<usize> = candidate_idx
        .iter()
        .copied()
        .filter(|index| !used.contains(index))
        .collect();
    if !unused.is_empty() {
        return Ok(unused[rng.gen_index(unused.len())]);
    }
    Ok(candidate_idx[rng.gen_index(candidate_idx.len())])
}

fn weighted_subset(
    pool: &[PoolCard],
    indexes: &[usize],
    used: &[usize],
    rarity: Rarity,
    skip_used: bool,
    hunts: &[HuntTarget],
    hunt_weight: u32,
    hunt_enabled: bool,
    rng: &mut impl DomainRng,
) -> Option<usize> {
    let subset: Vec<usize> = indexes
        .iter()
        .copied()
        .filter(|index| pool[*index].rarity == rarity)
        .filter(|index| !skip_used || !used.contains(index))
        .collect();
    if subset.is_empty() {
        return None;
    }
    let weights: Vec<u32> = subset
        .iter()
        .map(|index| {
            if hunt_enabled && hunts.iter().any(|hunt| hunt.card_id == pool[*index].id) {
                hunt_weight
            } else {
                1
            }
        })
        .collect();
    Some(subset[pick_weighted(rng, &weights)])
}

fn advance_hunts(
    pool: &[PoolCard],
    hunts: &[HuntTarget],
    cards: &[DrawnCard],
    genre_cards: &[PoolCard],
    genre_filter: Option<&str>,
    pack_size: u32,
    hunt_enabled: bool,
    cfg: &Config,
) -> (Vec<HuntTarget>, Vec<HuntReport>) {
    let mut hunts_out = Vec::new();
    let mut reports = Vec::with_capacity(hunts.len());
    for hunt in hunts {
        let card = pool.iter().find(|card| card.id == hunt.card_id);
        let applies = hunt_enabled
            && card.is_some_and(|card| genre_filter.map(|genre| card.genre == genre).unwrap_or(true));
        if !applies {
            hunts_out.push(hunt.clone());
            reports.push(HuntReport {
                card_id: hunt.card_id.clone(),
                chance_percent: 0.0,
                progress: hunt.progress,
                completed: false,
                applies: false,
            });
            continue;
        }
        let card = card.expect("applies means the card is in the pool");
        let chance = hunt_hit_chance_percent(
            &card.id,
            card.rarity,
            genre_cards,
            hunts,
            hunt.progress,
            pack_size,
            cfg,
        );
        let awarded = cards.iter().any(|drawn| drawn.card_id == hunt.card_id);
        if awarded {
            reports.push(HuntReport {
                card_id: hunt.card_id.clone(),
                chance_percent: chance,
                progress: 0,
                completed: true,
                applies: true,
            });
        } else {
            let progress = hunt.progress.saturating_add(1);
            hunts_out.push(HuntTarget {
                card_id: hunt.card_id.clone(),
                progress,
            });
            reports.push(HuntReport {
                card_id: hunt.card_id.clone(),
                chance_percent: chance,
                progress,
                completed: false,
                applies: true,
            });
        }
    }
    (hunts_out, reports)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config_from_str;
    use crate::rng::ScriptedRng;

    fn cfg() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    fn catalog() -> Vec<PoolCard> {
        let mut pool = Vec::new();
        for i in 0..8 {
            pool.push(PoolCard::new(format!("c{i}"), "impressionism", Rarity::Common));
        }
        pool.push(PoolCard::new("target", "impressionism", Rarity::Common));
        pool.push(PoolCard::new("epic", "impressionism", Rarity::Epic));
        pool.push(PoolCard::new("legend", "impressionism", Rarity::Legendary));
        pool.push(PoolCard::new("other", "realism", Rarity::Rare));
        pool
    }

    fn open<'a>(
        pool: &'a [PoolCard],
        owned: &HashSet<String>,
        pity: PityState,
        hunts: &[HuntTarget],
        rng: &mut impl DomainRng,
        kind: &PackKind,
    ) -> PackOpen {
        open_pack(
            pool,
            owned,
            pity,
            hunts,
            Some("impressionism"),
            rng,
            &cfg(),
            kind,
        )
        .unwrap()
    }

    #[test]
    fn genre_pack_returns_cost_and_five_non_empty_slots() {
        let pool = catalog();
        let owned = HashSet::new();
        let opened = open(
            &pool,
            &owned,
            PityState::default(),
            &[],
            &mut ScriptedRng::always(0),
            &PackKind::Genre,
        );
        assert_eq!(opened.coin_cost, 100);
        assert_eq!(opened.cards.len(), 5);
        assert!(opened.cards.iter().all(|card| !card.card_id.is_empty()));
        assert!(opened.cards.iter().all(|card| card.is_new && card.shards == 0));
    }

    #[test]
    fn duplicates_pay_the_shard_table_and_a_second_copy_in_the_pack_is_not_new() {
        let pool = vec![
            PoolCard::new("only", "impressionism", Rarity::Common),
            PoolCard::new("epic", "impressionism", Rarity::Epic),
            PoolCard::new("legend", "impressionism", Rarity::Legendary),
        ];
        let mut owned = HashSet::new();
        owned.insert("only".to_string());
        let mut cfg = cfg();
        cfg.packs.genre_size = 2;
        cfg.pity.epic_every = 100;
        cfg.pity.legend_every = 100;
        cfg.odds = crate::config::RarityMap {
            common: 1,
            rare: 0,
            epic: 0,
            legendary: 0,
        };
        let opened = open_pack(
            &pool,
            &owned,
            PityState::default(),
            &[],
            Some("impressionism"),
            &mut ScriptedRng::always(0),
            &cfg,
            &PackKind::Genre,
        )
        .unwrap();
        assert_eq!(opened.cards.len(), 2);
        assert!(opened.cards.iter().all(|card| card.card_id == "only"));
        assert!(opened.cards.iter().all(|card| !card.is_new));
        assert_eq!(opened.cards[0].shards, 5);
        assert_eq!(opened.cards[1].shards, 5);
    }

    #[test]
    fn shard_amounts_follow_rarity() {
        let cfg = cfg();
        assert_eq!(
            [5, 15, 50, 150],
            [
                cfg.duplicate_shards(Rarity::Common),
                cfg.duplicate_shards(Rarity::Rare),
                cfg.duplicate_shards(Rarity::Epic),
                cfg.duplicate_shards(Rarity::Legendary),
            ]
        );
    }

    #[test]
    fn pity_forces_epic_on_pack_6_and_legend_on_pack_25() {
        let pool = catalog();
        let owned = HashSet::new();
        let mut pity = PityState::default();
        let mut epic_gap = 0;
        let mut legend_gap = 0;
        for pack_no in 1..=25 {
            let opened = open(
                &pool,
                &owned,
                pity,
                &[],
                &mut ScriptedRng::always(0),
                &PackKind::Genre,
            );
            let epic = opened.cards.iter().any(|card| card.rarity.is_epic_or_better());
            let legend = opened.cards.iter().any(|card| card.rarity == Rarity::Legendary);
            if epic {
                epic_gap = 0;
            } else {
                epic_gap += 1;
                assert!(epic_gap < 6, "pack {pack_no} left an epic gap of {epic_gap}");
            }
            if legend {
                legend_gap = 0;
            } else {
                legend_gap += 1;
                assert!(legend_gap < 25, "pack {pack_no}");
            }
            if pack_no < 25 {
                assert!(!legend, "pack {pack_no} should not be forced legendary yet");
            } else {
                assert!(legend, "pack 25 is the legendary guarantee");
            }
            if pack_no % 6 == 0 {
                assert!(epic, "pack {pack_no} is an epic-or-better guarantee");
            }
            assert!(opened.pity.packs_since_epic < 6);
            assert!(opened.pity.packs_since_legend < 25);
            pity = opened.pity;
        }
        assert_eq!(pity.packs_since_legend, 0);
        assert_eq!(pity.packs_since_epic, 0);
    }

    #[test]
    fn a_natural_legendary_resets_both_counters() {
        let pool = catalog();
        let mut cfg = cfg();
        cfg.odds = crate::config::RarityMap {
            common: 0,
            rare: 0,
            epic: 0,
            legendary: 1,
        };
        let opened = open_pack(
            &pool,
            &HashSet::new(),
            PityState {
                packs_since_epic: 4,
                packs_since_legend: 9,
            },
            &[],
            Some("impressionism"),
            &mut ScriptedRng::always(0),
            &cfg,
            &PackKind::Genre,
        )
        .unwrap();
        assert!(opened.cards.iter().all(|card| card.rarity == Rarity::Legendary));
        assert_eq!(opened.pity.packs_since_epic, 0);
        assert_eq!(opened.pity.packs_since_legend, 0);
    }

    #[test]
    fn counters_move_once_per_pack() {
        let pool = catalog();
        let opened = open(
            &pool,
            &HashSet::new(),
            PityState::default(),
            &[],
            &mut ScriptedRng::always(0),
            &PackKind::Genre,
        );
        assert!(opened.cards.iter().all(|card| card.rarity == Rarity::Common));
        assert_eq!(opened.pity.packs_since_epic, 1);
        assert_eq!(opened.pity.packs_since_legend, 1);
    }

    #[test]
    fn hunt_pity_includes_the_target_on_the_pack_after_the_bar_fills() {
        let pool = catalog();
        let owned = HashSet::new();
        let mut hunts = vec![HuntTarget {
            card_id: "target".to_string(),
            progress: 0,
        }];
        for pack_no in 1..=6 {
            let opened = open(
                &pool,
                &owned,
                PityState::default(),
                &hunts,
                &mut ScriptedRng::always(0),
                &PackKind::Genre,
            );
            assert!(
                opened.cards.iter().all(|card| card.card_id != "target"),
                "pack {pack_no} should miss while the bar is still filling"
            );
            assert_eq!(opened.hunt_reports[0].progress, pack_no);
            assert!(!opened.hunt_reports[0].completed);
            hunts = opened.hunts;
        }
        assert_eq!(hunts[0].progress, 6);
        let guaranteed = open(
            &pool,
            &owned,
            PityState::default(),
            &hunts,
            &mut ScriptedRng::always(0),
            &PackKind::Genre,
        );
        assert!(guaranteed.cards.iter().any(|card| card.card_id == "target"));
        assert!(guaranteed.hunt_reports[0].completed);
        assert!(guaranteed.hunts.is_empty(), "a caught target frees the slot");
        assert!((guaranteed.hunt_reports[0].chance_percent - 100.0).abs() < 1e-9);
    }

    #[test]
    fn hunt_weight_beats_an_equal_card() {
        let pool = vec![
            PoolCard::new("a", "impressionism", Rarity::Rare),
            PoolCard::new("b", "impressionism", Rarity::Rare),
            PoolCard::new("c", "impressionism", Rarity::Rare),
            PoolCard::new("target", "impressionism", Rarity::Rare),
            PoolCard::new("epic", "impressionism", Rarity::Epic),
            PoolCard::new("legend", "impressionism", Rarity::Legendary),
        ];
        let mut cfg = cfg();
        cfg.packs.genre_size = 1;
        cfg.odds = crate::config::RarityMap {
            common: 0,
            rare: 1,
            epic: 0,
            legendary: 0,
        };
        cfg.pity.epic_every = 100_000;
        cfg.pity.legend_every = 100_000;
        let mut hits = 0;
        let mut rng = crate::rng::SplitMix64::seed_from_u64(7);
        let trials = 4_000;
        for _ in 0..trials {
            let opened = open_pack(
                &pool,
                &HashSet::new(),
                PityState::default(),
                &[HuntTarget {
                    card_id: "target".to_string(),
                    progress: 0,
                }],
                Some("impressionism"),
                &mut rng,
                &cfg,
                &PackKind::Genre,
            )
            .unwrap();
            if opened.cards[0].card_id == "target" {
                hits += 1;
            }
        }
        let rate = hits as f64 / f64::from(trials);
        assert!(
            (rate - 5.0 / 8.0).abs() < 0.05,
            "hunt weight 5 against three weight-1 cards, got {rate}"
        );
    }

    #[test]
    fn chance_matches_the_weight_model_and_is_100_when_pity_is_due() {
        let cards = vec![
            PoolCard::new("a", "impressionism", Rarity::Common),
            PoolCard::new("b", "impressionism", Rarity::Common),
            PoolCard::new("c", "impressionism", Rarity::Common),
            PoolCard::new("target", "impressionism", Rarity::Common),
        ];
        let mut cfg = cfg();
        cfg.packs.genre_size = 1;
        cfg.odds = crate::config::RarityMap {
            common: 1,
            rare: 0,
            epic: 0,
            legendary: 0,
        };
        let hunts = [HuntTarget {
            card_id: "target".to_string(),
            progress: 0,
        }];
        let got = hunt_hit_chance_percent("target", Rarity::Common, &cards, &hunts, 0, 1, &cfg);
        assert!((got - 62.5).abs() < 1e-9, "{got}");
        let due = hunt_hit_chance_percent("target", Rarity::Common, &cards, &hunts, 6, 5, &cfg);
        assert!((due - 100.0).abs() < 1e-9);
        let p = 5.0 / 8.0;
        cfg.packs.genre_size = 5;
        let five = hunt_hit_chance_percent("target", Rarity::Common, &cards, &hunts, 5, 5, &cfg);
        let expected = (1.0 - (1.0_f64 - p).powi(5)) * 100.0;
        assert!((five - expected).abs() < 1e-9, "{five} vs {expected}");
    }

    #[test]
    fn daily_gift_is_free_and_trail_keeps_the_guaranteed_card() {
        let pool = catalog();
        let owned = HashSet::new();
        let daily = open(
            &pool,
            &owned,
            PityState::default(),
            &[],
            &mut ScriptedRng::always(0),
            &PackKind::DailyGift,
        );
        assert_eq!(daily.coin_cost, 0);
        assert_eq!(daily.cards.len(), 2);

        let mut owned_legend = HashSet::new();
        owned_legend.insert("legend".to_string());
        let trail = open_pack(
            &pool,
            &owned_legend,
            PityState::default(),
            &[],
            Some("impressionism"),
            &mut ScriptedRng::always(0),
            &cfg(),
            &PackKind::Trail {
                guaranteed_card_id: "legend".to_string(),
            },
        )
        .unwrap();
        assert_eq!(trail.coin_cost, 0);
        assert_eq!(trail.cards.len(), 3);
        let guaranteed = trail
            .cards
            .iter()
            .find(|card| card.card_id == "legend")
            .unwrap();
        assert!(!guaranteed.is_new);
        assert_eq!(guaranteed.shards, 150);
    }

    #[test]
    fn onboarding_reuses_the_genre_pack_cost() {
        let opened = open(
            &catalog(),
            &HashSet::new(),
            PityState::default(),
            &[],
            &mut ScriptedRng::always(0),
            &PackKind::Onboarding,
        );
        assert_eq!(opened.coin_cost, 100);
        assert_eq!(opened.cards.len(), 5);
    }

    #[test]
    fn a_different_genre_does_not_advance_the_hunt() {
        let pool = catalog();
        let hunts = [HuntTarget {
            card_id: "other".to_string(),
            progress: 1,
        }];
        let opened = open(
            &pool,
            &HashSet::new(),
            PityState::default(),
            &hunts,
            &mut ScriptedRng::always(0),
            &PackKind::Genre,
        );
        assert_eq!(opened.hunts[0].progress, 1);
        assert!(!opened.hunt_reports[0].applies);
        assert!((opened.hunt_reports[0].chance_percent - 0.0).abs() < 1e-9);
    }

    #[test]
    fn empty_genre_and_too_many_hunts_fail() {
        let pool = catalog();
        let err = open_pack(
            &pool,
            &HashSet::new(),
            PityState::default(),
            &[],
            Some("cubism"),
            &mut ScriptedRng::always(0),
            &cfg(),
            &PackKind::Genre,
        )
        .unwrap_err();
        assert!(matches!(err, DomainError::EmptyGenre(_)));
        let hunts: Vec<_> = (0..4)
            .map(|i| HuntTarget {
                card_id: format!("c{i}"),
                progress: 0,
            })
            .collect();
        let err = open_pack(
            &pool,
            &HashSet::new(),
            PityState::default(),
            &hunts,
            Some("impressionism"),
            &mut ScriptedRng::always(0),
            &cfg(),
            &PackKind::Genre,
        )
        .unwrap_err();
        assert_eq!(err, DomainError::TooManyHunts);
    }
}
