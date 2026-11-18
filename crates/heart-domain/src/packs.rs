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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackKind {
    /// `genre_size` cards, costs `genre_cost`.
    Genre,
    /// Same draw rules as [`PackKind::Genre`], including cost and pity.
    /// Onboarding grants the coins separately; the caller still spends them here.
    Onboarding,
    /// `daily_gift_size` cards, no coin cost.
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
pub struct PackOpen {
    pub cards: Vec<DrawnCard>,
    /// Coins the caller should charge. Zero for the daily gift and the trail pack.
    pub coin_cost: u32,
    pub pity: PityState,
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
/// Guarantees are never dropped to keep the nominal size. If fixed cards
/// already fill the pack and pity still needs a rarity, one extra card is
/// appended. A pity rarity is drawn from the genre when possible, otherwise
/// from the rest of the catalog. If the catalog has no such card, this returns
/// [`DomainError::RarityUnavailable`] instead of an empty slot.
pub fn open_pack(
    pool: &[PoolCard],
    owned_ids: &HashSet<String>,
    pity: PityState,
    genre_filter: Option<&str>,
    rng: &mut impl DomainRng,
    cfg: &Config,
    kind: &PackKind,
) -> Result<PackOpen, DomainError> {
    let (size, coin_cost, require_genre) = match kind {
        PackKind::Genre | PackKind::Onboarding => (cfg.packs.genre_size, cfg.packs.genre_cost, true),
        PackKind::DailyGift => (cfg.packs.daily_gift_size, 0, false),
        PackKind::Trail { .. } => (1 + cfg.packs.trail_extra_cards, 0, false),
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

    let mut forced: Vec<usize> = Vec::new();
    if let PackKind::Trail { guaranteed_card_id } = kind {
        let index = pool
            .iter()
            .position(|card| &card.id == guaranteed_card_id)
            .ok_or_else(|| DomainError::UnknownCard(guaranteed_card_id.clone()))?;
        forced.push(index);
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
            pick_index(pool, &candidate_idx, &used, slot, rng)?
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

    Ok(PackOpen {
        cards,
        coin_cost,
        pity: pity_out,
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
            Some((best_rank, best_index)) => rank < best_rank || (rank == best_rank && index > best_index),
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
    rng: &mut impl DomainRng,
) -> Result<usize, DomainError> {
    if let Some(index) = uniform_subset(pool, candidate_idx, used, slot.rarity, true, rng) {
        return Ok(index);
    }
    if let Some(index) = uniform_subset(pool, candidate_idx, used, slot.rarity, false, rng) {
        return Ok(index);
    }
    if slot.pity_forced {
        let anywhere: Vec<usize> = (0..pool.len()).collect();
        if let Some(index) = uniform_subset(pool, &anywhere, used, slot.rarity, false, rng) {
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

fn uniform_subset(
    pool: &[PoolCard],
    indexes: &[usize],
    used: &[usize],
    rarity: Rarity,
    skip_used: bool,
    rng: &mut impl DomainRng,
) -> Option<usize> {
    let subset: Vec<usize> = indexes
        .iter()
        .copied()
        .filter(|index| pool[*index].rarity == rarity)
        .filter(|index| !skip_used || !used.contains(index))
        .collect();
    if subset.is_empty() {
        None
    } else {
        Some(subset[rng.gen_index(subset.len())])
    }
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

    fn open(pool: &[PoolCard], owned: &HashSet<String>, pity: PityState, rng: &mut impl DomainRng, kind: &PackKind) -> PackOpen {
        open_pack(pool, owned, pity, Some("impressionism"), rng, &cfg(), kind).unwrap()
    }

    #[test]
    fn genre_pack_returns_cost_and_five_non_empty_slots() {
        let pool = catalog();
        let owned = HashSet::new();
        let opened = open(&pool, &owned, PityState::default(), &mut ScriptedRng::always(0), &PackKind::Genre);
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
            let opened = open(&pool, &owned, pity, &mut ScriptedRng::always(0), &PackKind::Genre);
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
        let opened = open(&pool, &HashSet::new(), PityState::default(), &mut ScriptedRng::always(0), &PackKind::Genre);
        assert!(opened.cards.iter().all(|card| card.rarity == Rarity::Common));
        assert_eq!(opened.pity.packs_since_epic, 1);
        assert_eq!(opened.pity.packs_since_legend, 1);
    }

    #[test]
    fn daily_gift_is_free_and_trail_keeps_the_guaranteed_card() {
        let pool = catalog();
        let owned = HashSet::new();
        let daily = open(&pool, &owned, PityState::default(), &mut ScriptedRng::always(0), &PackKind::DailyGift);
        assert_eq!(daily.coin_cost, 0);
        assert_eq!(daily.cards.len(), 2);

        let mut owned_legend = HashSet::new();
        owned_legend.insert("legend".to_string());
        let trail = open_pack(
            &pool,
            &owned_legend,
            PityState::default(),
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
        let guaranteed = trail.cards.iter().find(|card| card.card_id == "legend").unwrap();
        assert!(!guaranteed.is_new);
        assert_eq!(guaranteed.shards, 150);
    }

    #[test]
    fn onboarding_reuses_the_genre_pack_cost() {
        let opened = open(
            &catalog(),
            &HashSet::new(),
            PityState::default(),
            &mut ScriptedRng::always(0),
            &PackKind::Onboarding,
        );
        assert_eq!(opened.coin_cost, 100);
        assert_eq!(opened.cards.len(), 5);
    }

    #[test]
    fn empty_genre_fails() {
        let pool = catalog();
        let err = open_pack(
            &pool,
            &HashSet::new(),
            PityState::default(),
            Some("cubism"),
            &mut ScriptedRng::always(0),
            &cfg(),
            &PackKind::Genre,
        )
        .unwrap_err();
        assert!(matches!(err, DomainError::EmptyGenre(_)));
    }
}
