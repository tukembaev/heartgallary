//! Showcase bonuses. Five slots. Strength is rarity percent times the mastery
//! multiplier. Coin-percent cards share a cap of `bonus.coin_cap` (25%).
//!
//! Bonuses never change pack odds and never grant energy. They also do not
//! create a coin reward out of zero: free practice stays unpaid. A legendary
//! card may set `unique`; the flag is reported and does not add percent, energy,
//! or a second use. Precise Eye removes one wrong option once a day. Second
//! Chance retries once a day for that genre. Coin percent applies on every
//! rewarded answer in the card's genre, scaled so the showcase sum stays at
//! the cap.

use crate::config::Config;
use crate::error::DomainError;
use crate::mastery::MasteryLevel;
use crate::rarity::Rarity;

pub const SHOWCASE_SLOTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BonusKind {
    /// Remove one wrong option, once per day.
    PreciseEye,
    /// Retry a miss in this genre, once per day.
    SecondChance,
    /// Extra coins on correct answers in this genre.
    CoinPercent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShowcaseSlot {
    pub card_id: String,
    pub genre: String,
    pub rarity: Rarity,
    pub mastery: MasteryLevel,
    pub kind: BonusKind,
    /// Legendary cards may set this. It does not change the numeric strength.
    pub unique: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotStrength {
    pub card_id: String,
    pub genre: String,
    pub kind: BonusKind,
    /// `(rarity_percent / 100) * mastery_multiplier`, before the coin cap.
    pub strength: f64,
    pub unique: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShowcaseBonuses {
    pub slots: Vec<SlotStrength>,
    /// Sum of coin-percent strength after the cap. Never above `coin_cap`.
    pub coin_fraction: f64,
    /// Capped coin fraction for answers in that genre.
    pub coin_fraction_by_genre: Vec<(String, f64)>,
    pub precise_eye: bool,
    pub second_chance_genres: Vec<String>,
}

/// Resolve up to five showcase cards.
///
/// Strength = `(rarity percent / 100) * mastery multiplier`. Default mastery
/// multipliers are Seen 1, Recognized 1.25, Known 1.5, Master 2. Default
/// percents are 1 / 2 / 4 / 6. A legendary master is therefore 12% before the
/// cap. If the raw coin-percent sum exceeds `coin_cap`, every coin-percent
/// card is scaled by the same ratio. Precise Eye and Second Chance do not add
/// to the coin sum. More than five cards, a repeated card, or `unique` on a
/// non-legendary is an error.
pub fn resolve_showcase(slots: &[ShowcaseSlot], cfg: &Config) -> Result<ShowcaseBonuses, DomainError> {
    if slots.len() > SHOWCASE_SLOTS {
        return Err(DomainError::TooManySlots);
    }
    let mut seen = Vec::new();
    let mut resolved = Vec::with_capacity(slots.len());
    for slot in slots {
        if slot.card_id.is_empty() || seen.iter().any(|id: &String| id == &slot.card_id) {
            return Err(DomainError::DuplicateShowcaseCard(slot.card_id.clone()));
        }
        if slot.unique && slot.rarity != Rarity::Legendary {
            return Err(DomainError::UniqueBonusRequiresLegendary);
        }
        seen.push(slot.card_id.clone());
        resolved.push(SlotStrength {
            card_id: slot.card_id.clone(),
            genre: slot.genre.clone(),
            kind: slot.kind,
            strength: strength(slot, cfg),
            unique: slot.unique && slot.rarity == Rarity::Legendary,
        });
    }

    let raw: f64 = resolved
        .iter()
        .filter(|slot| slot.kind == BonusKind::CoinPercent)
        .map(|slot| slot.strength)
        .sum();
    let cap = cfg.bonus.coin_cap;
    let coin_fraction = if raw > cap { cap } else { raw };
    let scale = if raw > cap && raw > 0.0 { cap / raw } else { 1.0 };

    let mut by_genre: Vec<(String, f64)> = Vec::new();
    for slot in resolved.iter().filter(|slot| slot.kind == BonusKind::CoinPercent) {
        let share = slot.strength * scale;
        if let Some((_, total)) = by_genre.iter_mut().find(|(genre, _)| genre == &slot.genre) {
            *total += share;
        } else {
            by_genre.push((slot.genre.clone(), share));
        }
    }

    let mut second_chance_genres = Vec::new();
    for slot in resolved.iter().filter(|slot| slot.kind == BonusKind::SecondChance) {
        if !second_chance_genres.iter().any(|genre: &String| genre == &slot.genre) {
            second_chance_genres.push(slot.genre.clone());
        }
    }

    Ok(ShowcaseBonuses {
        precise_eye: resolved.iter().any(|slot| slot.kind == BonusKind::PreciseEye),
        second_chance_genres,
        slots: resolved,
        coin_fraction,
        coin_fraction_by_genre: by_genre,
    })
}

fn strength(slot: &ShowcaseSlot, cfg: &Config) -> f64 {
    let percent = f64::from(cfg.bonus.rarity_percent.get(slot.rarity));
    let multiplier = match slot.mastery {
        MasteryLevel::Seen => cfg.bonus.mastery_multiplier.seen,
        MasteryLevel::Recognized => cfg.bonus.mastery_multiplier.recognized,
        MasteryLevel::Known => cfg.bonus.mastery_multiplier.known,
        MasteryLevel::Master => cfg.bonus.mastery_multiplier.master,
    };
    (percent / 100.0) * multiplier
}

/// Add the genre's capped coin bonus. A base of 0 stays 0, so a museum bonus
/// cannot turn free practice into coins. Rounding is half away from zero.
pub fn coins_with_museum_bonus(base_coins: u32, genre: &str, bonuses: &ShowcaseBonuses) -> u32 {
    if base_coins == 0 {
        return 0;
    }
    let fraction = bonuses
        .coin_fraction_by_genre
        .iter()
        .find(|(name, _)| name == genre)
        .map(|(_, fraction)| *fraction)
        .unwrap_or(0.0);
    let extra = (f64::from(base_coins) * fraction).round();
    let extra = if extra.is_finite() && extra > 0.0 {
        extra.min(u32::MAX as f64) as u32
    } else {
        0
    };
    base_coins.saturating_add(extra)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BonusUsage {
    pub precise_eye_day: Option<i64>,
    pub second_chance_days: Vec<(String, i64)>,
}

/// Precise Eye is ready when the showcase has one and it was not used today.
pub fn precise_eye_available(bonuses: &ShowcaseBonuses, usage: &BonusUsage, today: i64) -> bool {
    bonuses.precise_eye && usage.precise_eye_day != Some(today)
}

/// Second Chance is once per genre per day, not once per card.
pub fn second_chance_available(
    bonuses: &ShowcaseBonuses,
    genre: &str,
    usage: &BonusUsage,
    today: i64,
) -> bool {
    bonuses.second_chance_genres.iter().any(|owned| owned == genre)
        && !usage
            .second_chance_days
            .iter()
            .any(|(used_genre, day)| used_genre == genre && *day == today)
}

pub fn mark_precise_eye_used(mut usage: BonusUsage, today: i64) -> BonusUsage {
    usage.precise_eye_day = Some(today);
    usage
}

pub fn mark_second_chance_used(mut usage: BonusUsage, genre: &str, today: i64) -> BonusUsage {
    if let Some((_, day)) = usage
        .second_chance_days
        .iter_mut()
        .find(|(used, _)| used == genre)
    {
        *day = today;
    } else {
        usage.second_chance_days.push((genre.to_string(), today));
    }
    usage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config_from_str;

    fn cfg() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    fn slot(id: &str, genre: &str, kind: BonusKind) -> ShowcaseSlot {
        ShowcaseSlot {
            card_id: id.into(),
            genre: genre.into(),
            rarity: Rarity::Legendary,
            mastery: MasteryLevel::Master,
            kind,
            unique: true,
        }
    }

    #[test]
    fn five_legendary_masters_cap_coin_percent_at_25() {
        let cfg = cfg();
        let slots: Vec<_> = (0..5)
            .map(|index| slot(&format!("L{index}"), "expressionism", BonusKind::CoinPercent))
            .collect();
        let bonuses = resolve_showcase(&slots, &cfg).unwrap();
        assert!((bonuses.coin_fraction - 0.25).abs() < 1e-9);
        assert!(bonuses.coin_fraction <= cfg.bonus.coin_cap + 1e-12);
        let genre = bonuses
            .coin_fraction_by_genre
            .iter()
            .find(|(name, _)| name == "expressionism")
            .unwrap()
            .1;
        assert!((genre - 0.25).abs() < 1e-9);
        assert_eq!(coins_with_museum_bonus(8, "expressionism", &bonuses), 10);
        assert_eq!(coins_with_museum_bonus(0, "expressionism", &bonuses), 0);
        assert!(bonuses.slots.iter().all(|slot| slot.unique));
    }

    #[test]
    fn strength_formula_and_non_coin_kinds_do_not_raise_the_cap() {
        let cfg = cfg();
        let common = ShowcaseSlot {
            card_id: "c".into(),
            genre: "realism".into(),
            rarity: Rarity::Common,
            mastery: MasteryLevel::Seen,
            kind: BonusKind::CoinPercent,
            unique: false,
        };
        let rare = ShowcaseSlot {
            card_id: "r".into(),
            genre: "realism".into(),
            rarity: Rarity::Rare,
            mastery: MasteryLevel::Recognized,
            kind: BonusKind::PreciseEye,
            unique: false,
        };
        let bonuses = resolve_showcase(&[common, rare], &cfg).unwrap();
        assert!((bonuses.slots[0].strength - 0.01).abs() < 1e-12);
        assert!((bonuses.slots[1].strength - 0.025).abs() < 1e-12);
        assert!((bonuses.coin_fraction - 0.01).abs() < 1e-12);
        assert!(bonuses.precise_eye);
        let before = cfg.clone();
        let _ = resolve_showcase(
            &[ShowcaseSlot {
                card_id: "only".into(),
                genre: "realism".into(),
                rarity: Rarity::Legendary,
                mastery: MasteryLevel::Seen,
                kind: BonusKind::PreciseEye,
                unique: false,
            }],
            &before,
        )
        .unwrap();
        assert_eq!(before.odds, cfg.odds);
        assert_eq!(before.energy, cfg.energy);
    }

    #[test]
    fn precise_eye_and_second_chance_are_once_per_day() {
        let cfg = cfg();
        let bonuses = resolve_showcase(
            &[
                slot("eye", "realism", BonusKind::PreciseEye),
                slot("light", "impressionism", BonusKind::SecondChance),
                slot("light-2", "impressionism", BonusKind::SecondChance),
                slot("sharp", "expressionism", BonusKind::SecondChance),
            ],
            &cfg,
        )
        .unwrap();
        let usage = BonusUsage::default();
        assert!(precise_eye_available(&bonuses, &usage, 10));
        let used = mark_precise_eye_used(usage, 10);
        assert!(!precise_eye_available(&bonuses, &used, 10));
        assert!(precise_eye_available(&bonuses, &used, 11));

        assert!(second_chance_available(&bonuses, "impressionism", &used, 10));
        let used = mark_second_chance_used(used, "impressionism", 10);
        assert!(!second_chance_available(&bonuses, "impressionism", &used, 10));
        assert!(second_chance_available(&bonuses, "expressionism", &used, 10));
        assert!(second_chance_available(&bonuses, "impressionism", &used, 11));
    }

    #[test]
    fn rejects_a_sixth_slot_and_a_common_unique_flag() {
        let cfg = cfg();
        let slots: Vec<_> = (0..6)
            .map(|index| slot(&format!("c{index}"), "realism", BonusKind::CoinPercent))
            .collect();
        assert_eq!(
            resolve_showcase(&slots, &cfg).unwrap_err(),
            DomainError::TooManySlots
        );
        let common_unique = ShowcaseSlot {
            card_id: "c".into(),
            genre: "realism".into(),
            rarity: Rarity::Common,
            mastery: MasteryLevel::Seen,
            kind: BonusKind::CoinPercent,
            unique: true,
        };
        assert_eq!(
            resolve_showcase(&[common_unique], &cfg).unwrap_err(),
            DomainError::UniqueBonusRequiresLegendary
        );
    }
}
