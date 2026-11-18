//! Dismantle extra copies into shards, and melt extras of one style into a
//! card the player does not own.
//!
//! Nothing here spends a balance or writes a collection. The caller applies
//! [`Dismantle`] or [`MeltOutcome`]. Melt never costs coins or shards: the
//! price is extra copies. Legendary cards are not a melt target; the recipes
//! are common → rare and rare → epic, and the copy counts come from
//! `melt.recipes`.
//!
//! Craft shard prices and the legendary «Знаю» gate live on `melt` as well.
//! This module does not check a database for that gate.

use crate::config::Config;
use crate::error::DomainError;
use crate::mastery::MasteryLevel;
use crate::rarity::Rarity;
use crate::rng::DomainRng;

/// One owned artwork and how many copies the player holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardStack {
    pub artwork_id: String,
    pub rarity: Rarity,
    pub count: u32,
}

/// Copies to remove from one stack. The last copy is never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackChange {
    pub artwork_id: String,
    pub remove: u32,
}

/// Shard plan for a dismantle. `changes` is empty when nothing was extra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dismantle {
    pub shards: u32,
    pub changes: Vec<StackChange>,
}

/// Which melt recipe to run. Targets are the next rarity, never legendary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeltRecipe {
    /// `melt.recipes.common_extras` extra commons become one unowned rare.
    CommonsToRare,
    /// `melt.recipes.rare_extras` extra rares become one unowned epic.
    RaresToEpic,
}

impl MeltRecipe {
    pub fn source(self) -> Rarity {
        match self {
            Self::CommonsToRare => Rarity::Common,
            Self::RaresToEpic => Rarity::Rare,
        }
    }

    pub fn target(self) -> Rarity {
        match self {
            Self::CommonsToRare => Rarity::Rare,
            Self::RaresToEpic => Rarity::Epic,
        }
    }

    pub fn extras_required(self, cfg: &Config) -> u32 {
        match self {
            Self::CommonsToRare => cfg.melt.recipes.common_extras,
            Self::RaresToEpic => cfg.melt.recipes.rare_extras,
        }
    }
}

/// Explicit extras to spend. `qty` may not include the last copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeltPick {
    pub artwork_id: String,
    pub qty: u32,
}

/// Stacks to decrement, and the artwork id chosen from `candidates`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeltOutcome {
    pub changes: Vec<StackChange>,
    pub yielded_artwork_id: String,
}

/// Copies past the one that must stay. A count of 0 or 1 has no extras.
pub fn extra_copies(count: u32) -> u32 {
    count.saturating_sub(1)
}

/// Dismantle `qty` extra copies of one stack.
///
/// `qty` of 0 yields nothing. `qty` above the extras, including a request
/// that would take the last copy, is [`DomainError::LastCopy`].
pub fn dismantle_copies(stack: &CardStack, qty: u32, cfg: &Config) -> Result<Dismantle, DomainError> {
    if qty == 0 {
        return Ok(Dismantle {
            shards: 0,
            changes: Vec::new(),
        });
    }
    if qty > extra_copies(stack.count) {
        return Err(DomainError::LastCopy(stack.artwork_id.clone()));
    }
    Ok(plan(stack, qty, cfg))
}

/// Dismantle every extra copy of one stack. A single copy yields 0 shards.
pub fn dismantle_extras(stack: &CardStack, cfg: &Config) -> Dismantle {
    let qty = extra_copies(stack.count);
    if qty == 0 {
        Dismantle {
            shards: 0,
            changes: Vec::new(),
        }
    } else {
        plan(stack, qty, cfg)
    }
}

/// Sum the extras of every stack. The API may pass one style or the whole
/// collection. Stacks with no extras are skipped.
pub fn dismantle_stacks(stacks: &[CardStack], cfg: &Config) -> Dismantle {
    let mut shards = 0u32;
    let mut changes = Vec::new();
    for stack in stacks {
        let qty = extra_copies(stack.count);
        if qty == 0 {
            continue;
        }
        shards = shards.saturating_add(shard_yield(stack.rarity, qty, cfg));
        changes.push(StackChange {
            artwork_id: stack.artwork_id.clone(),
            remove: qty,
        });
    }
    Dismantle { shards, changes }
}

/// Count of cards at `melt.legendary_craft_mastery` (default «Знаю») required
/// before a legendary craft, and that mastery level. No collection is read.
pub fn legendary_craft_requirement(cfg: &Config) -> (u32, MasteryLevel) {
    (cfg.melt.legendary_craft_known, cfg.melt.legendary_craft_mastery)
}

/// Melt extras of one style into an unowned card.
///
/// `candidates` is the caller's list of not-owned artworks of the recipe's
/// target rarity. An empty list is [`DomainError::NothingToGain`] and
/// consumes nothing. `yield_index` is reduced modulo that list, so the API
/// may pass any integer or the index from [`melt_with_rng`].
///
/// `selection` of `None` spends extras from the stacks with the highest
/// count first (ties break by artwork id). `Some` spends exactly the recipe
/// cost from those picks and refuses a pick that would take the last copy.
pub fn melt(
    stacks: &[CardStack],
    recipe: MeltRecipe,
    selection: Option<&[MeltPick]>,
    candidates: &[String],
    yield_index: usize,
    cfg: &Config,
) -> Result<MeltOutcome, DomainError> {
    if candidates.is_empty() {
        return Err(DomainError::NothingToGain);
    }
    let changes = match selection {
        None => take_highest(stacks, recipe, cfg)?,
        Some(picks) => take_selection(stacks, recipe, picks, cfg)?,
    };
    let index = yield_index % candidates.len();
    Ok(MeltOutcome {
        changes,
        yielded_artwork_id: candidates[index].clone(),
    })
}

/// [`melt`] with the yielded card chosen by `rng`.
///
/// An empty candidate list returns [`DomainError::NothingToGain`] before
/// the generator is drawn.
pub fn melt_with_rng(
    stacks: &[CardStack],
    recipe: MeltRecipe,
    selection: Option<&[MeltPick]>,
    candidates: &[String],
    rng: &mut impl DomainRng,
    cfg: &Config,
) -> Result<MeltOutcome, DomainError> {
    if candidates.is_empty() {
        return Err(DomainError::NothingToGain);
    }
    let index = rng.gen_index(candidates.len());
    melt(stacks, recipe, selection, candidates, index, cfg)
}

fn plan(stack: &CardStack, qty: u32, cfg: &Config) -> Dismantle {
    Dismantle {
        shards: shard_yield(stack.rarity, qty, cfg),
        changes: vec![StackChange {
            artwork_id: stack.artwork_id.clone(),
            remove: qty,
        }],
    }
}

fn shard_yield(rarity: Rarity, qty: u32, cfg: &Config) -> u32 {
    cfg.melt.dismantle_shards.get(rarity).saturating_mul(qty)
}

fn take_highest(stacks: &[CardStack], recipe: MeltRecipe, cfg: &Config) -> Result<Vec<StackChange>, DomainError> {
    let source = recipe.source();
    let mut eligible: Vec<&CardStack> = stacks
        .iter()
        .filter(|stack| stack.rarity == source && extra_copies(stack.count) > 0)
        .collect();
    eligible.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.artwork_id.cmp(&right.artwork_id))
    });
    let mut need = recipe.extras_required(cfg);
    let mut changes = Vec::new();
    for stack in eligible {
        if need == 0 {
            break;
        }
        let take = extra_copies(stack.count).min(need);
        changes.push(StackChange {
            artwork_id: stack.artwork_id.clone(),
            remove: take,
        });
        need -= take;
    }
    if need > 0 {
        return Err(DomainError::NotEnoughExtras);
    }
    Ok(changes)
}

fn take_selection(
    stacks: &[CardStack],
    recipe: MeltRecipe,
    picks: &[MeltPick],
    cfg: &Config,
) -> Result<Vec<StackChange>, DomainError> {
    let source = recipe.source();
    let required = recipe.extras_required(cfg);
    let mut seen = Vec::new();
    let mut changes = Vec::new();
    let mut taken = 0u32;
    for pick in picks {
        if pick.qty == 0 || seen.iter().any(|id: &String| id == &pick.artwork_id) {
            return Err(DomainError::BadMeltSelection);
        }
        seen.push(pick.artwork_id.clone());
        let stack = stacks
            .iter()
            .find(|stack| stack.artwork_id == pick.artwork_id)
            .ok_or_else(|| DomainError::UnknownCard(pick.artwork_id.clone()))?;
        if stack.rarity != source {
            return Err(DomainError::WrongMeltCard(pick.artwork_id.clone()));
        }
        if pick.qty > extra_copies(stack.count) {
            return Err(DomainError::LastCopy(pick.artwork_id.clone()));
        }
        taken = taken.saturating_add(pick.qty);
        changes.push(StackChange {
            artwork_id: pick.artwork_id.clone(),
            remove: pick.qty,
        });
    }
    if taken < required {
        return Err(DomainError::NotEnoughExtras);
    }
    if taken > required {
        return Err(DomainError::BadMeltSelection);
    }
    Ok(changes)
}
