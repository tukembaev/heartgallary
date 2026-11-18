//! Adapter over `heart-domain`.
//!
//! Pack draws, mastery, rewards, energy, crafting, and answer checks call that
//! crate. This file does not contain a second pack RNG.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use heart_domain::config::{
    AccessCfg, BonusCfg, CalibrationCfg, CompletionCfg, CraftCfg, EnergyCfg, KnowledgeCfg, LessonCfg, MasteryCfg,
    MasteryXpCfg, MeltCfg, MeltRecipes, OffersCfg, PackCfg, PathCfg, PityCfg, PointsCfg, QuestCfg, QuestsCfg,
    RarityMap, ScoredCfg, ShardCfg, StyleCfg, UnlockCfg,
};
use heart_domain::museum::{coins_with_museum_bonus, resolve_showcase, BonusKind, ShowcaseSlot};
use heart_domain::rarity::Rarity;
use heart_domain::{
    apply_mastery, energy_at, open_pack, try_spend, try_spend_cost, AnswerFormat, Config, DomainError, DomainRng,
    EnergySpend, EnergyState, MasteryCard, MasteryEvent, MasteryLevel, PackKind, PackOpen, PityState, PoolCard,
};
use heart_domain::mastery::Review;

use crate::economy::Economy;

pub use heart_domain::{
    author_title_bonus, can_craft, daily_painting_reward, difficulty_hint, is_famous, is_fast_answer,
    match_answer, onboarding_coins, quiz_coins, settle_quiz, Difficulty, SplitMix64,
};

/// Maps the economy document onto [`Config`].
///
/// YAML keeps `familiar` / `know` / `master` and `common_to_rare_extras` /
/// `rare_to_epic_extras`. The domain names those `recognized` / `known` /
/// `master` (Узнал / Знаю / Мастер) and `common_extras` / `rare_extras`.
/// `legendary_craft_mastery` is not in the document; the domain default is
/// [`MasteryLevel::Known`]. Pack opens do not receive hunt targets.
pub fn to_config(economy: &Economy) -> Config {
    let percent = rarity_points(&economy.bonus.rarity_percent);
    Config {
        version: economy.version.max(0) as u32,
        energy: EnergyCfg {
            max: pos(economy.energy.max),
            regen_seconds: pos(economy.energy.regen_seconds),
        },
        coins: heart_domain::config::CoinCfg {
            quiz_min: pos(economy.coins.quiz_min),
            quiz_max: pos(economy.coins.quiz_max),
            daily_painting: pos(economy.coins.daily_painting),
            daily_shards: pos(economy.coins.daily_shards),
            streak_step: economy.coins.streak_step,
            streak_cap: economy.coins.streak_cap,
            author_bonus: pos(economy.coins.author_bonus),
            title_bonus: pos(economy.coins.title_bonus),
            famous_bonus_factor: economy.coins.famous_bonus_factor,
            onboarding_total: pos(economy.coins.onboarding_total),
        },
        packs: PackCfg {
            genre_size: pos(economy.packs.genre_size),
            genre_cost: pos(economy.packs.genre_cost),
            daily_gift_size: pos(economy.packs.daily_gift_size),
            trail_extra_cards: pos(economy.packs.trail_extra_cards),
        },
        odds: map_counts(&economy.odds),
        pity: PityCfg {
            epic_every: pos(economy.pity.epic_every),
            legend_every: pos(economy.pity.legend_every),
        },
        shards: ShardCfg {
            duplicate: map_counts(&economy.shards),
        },
        craft: CraftCfg {
            common: pos(economy.craft.common),
            rare: pos(economy.craft.rare),
            epic: pos(economy.craft.epic),
            legendary: pos(economy.craft.legendary),
            legend_known_required: pos(economy.craft.legend_known_required),
        },
        mastery: MasteryCfg {
            intervals_days: economy
                .mastery
                .intervals_days
                .iter()
                .map(|day| pos(*day))
                .collect(),
        },
        bonus: BonusCfg {
            coin_cap: economy.bonus.coin_cap,
            rarity_percent: percent,
            mastery_multiplier: heart_domain::config::MasteryMultiplier {
                seen: economy.bonus.mastery_multiplier.seen,
                recognized: economy.bonus.mastery_multiplier.recognized,
                known: economy.bonus.mastery_multiplier.known,
                master: economy.bonus.mastery_multiplier.master,
            },
        },
        accuracy_target: heart_domain::config::AccuracyTarget {
            low: economy.accuracy_target.low,
            high: economy.accuracy_target.high,
        },
        fast_answer_ms: economy.fast_answer_ms.max(0) as u64,
        famous_sitelinks: pos(economy.famous_sitelinks),
        paths: PathCfg {
            lesson: LessonCfg {
                energy: pos(economy.paths.lesson.energy),
                xp: pos(economy.paths.lesson.xp).max(1),
                coins: pos(economy.paths.lesson.coins),
                shards: pos(economy.paths.lesson.shards),
            },
            practice: ScoredCfg {
                energy: pos(economy.paths.practice.energy).max(1),
                xp: pos(economy.paths.practice.xp).max(1),
                pass_percent: percent_or(economy.paths.practice.pass_percent, 70),
                coins: pos(economy.paths.practice.coins),
                shards: pos(economy.paths.practice.shards),
            },
            exam: ScoredCfg {
                energy: pos(economy.paths.exam.energy).max(1),
                xp: pos(economy.paths.exam.xp).max(1),
                pass_percent: percent_or(economy.paths.exam.pass_percent, 80),
                coins: pos(economy.paths.exam.coins),
                shards: pos(economy.paths.exam.shards),
            },
            completion: CompletionCfg {
                coins_per_section: pos(economy.paths.completion.coins_per_section),
                coins_min: pos(economy.paths.completion.coins_min),
                coins_max: pos(economy.paths.completion.coins_max),
                shards: pos(economy.paths.completion.shards),
            },
        },
        unlocks: UnlockCfg {
            lesson_min: pos(economy.unlocks.lesson_min).max(1),
            lesson_max: pos(economy.unlocks.lesson_max).max(pos(economy.unlocks.lesson_min).max(1)),
            exam_min: pos(economy.unlocks.exam_min).max(1),
            exam_max: pos(economy.unlocks.exam_max).max(pos(economy.unlocks.exam_min).max(1)),
            exam_growth: if economy.unlocks.exam_growth.is_finite() && economy.unlocks.exam_growth >= 1.0 {
                economy.unlocks.exam_growth
            } else {
                1.15
            },
            baseline_per_genre: pos(economy.unlocks.baseline_per_genre).max(1),
            milestone_every_exams: pos(economy.unlocks.milestone_every_exams).max(1),
            milestone_size: pos(economy.unlocks.milestone_size).max(1),
            shortage_shards_per_work: pos(economy.unlocks.shortage_shards_per_work),
        },
        quests: QuestsCfg {
            items: economy
                .quests
                .items
                .iter()
                .map(|item| QuestCfg {
                    key: item.key.clone(),
                    goal: pos(item.goal).max(1),
                    coins: pos(item.coins),
                    shards: pos(item.shards),
                    chest: item.chest,
                })
                .collect(),
        },
        access: AccessCfg {
            depth_by_rarity: map_counts(&economy.access.depth_by_rarity),
        },
        style: StyleCfg {
            coin_price: pos(economy.style.coin_price),
        },
        points: PointsCfg {
            by_rarity: map_counts(&economy.points.by_rarity),
            calibration: CalibrationCfg {
                trials: pos(economy.points.calibration.trials),
                percentile: pos(economy.points.calibration.percentile),
                viable_min: economy.points.calibration.viable_min,
                viable_max: economy.points.calibration.viable_max,
            },
        },
        melt: MeltCfg {
            dismantle_shards: map_counts(&economy.melt.dismantle_shards),
            craft_shards: map_counts(&economy.melt.craft_shards),
            legendary_craft_known: pos(economy.melt.legendary_craft_known),
            legendary_craft_mastery: heart_domain::MasteryLevel::Known,
            recipes: MeltRecipes {
                common_extras: pos(economy.melt.recipes.common_to_rare_extras),
                rare_extras: pos(economy.melt.recipes.rare_to_epic_extras),
            },
        },
        knowledge: KnowledgeCfg {
            min_reference_xp: pos(economy.knowledge.min_reference_xp),
            mastery_xp: MasteryXpCfg {
                recognized: pos(economy.knowledge.mastery_xp.familiar),
                known: pos(economy.knowledge.mastery_xp.know),
                master: pos(economy.knowledge.mastery_xp.master),
            },
            answer_xp: pos(economy.knowledge.answer_xp),
            level_fractions: economy.knowledge.level_fractions.clone(),
        },
        offers: OffersCfg {
            prices: map_counts(&economy.offers.prices),
        },
    }
}

fn pos(value: i32) -> u32 {
    value.max(0) as u32
}

fn percent_or(value: i32, fallback: u32) -> u32 {
    let value = pos(value);
    if (1..=100).contains(&value) { value } else { fallback }
}

fn map_counts(counts: &crate::economy::RarityCounts) -> RarityMap {
    RarityMap {
        common: pos(counts.common),
        rare: pos(counts.rare),
        epic: pos(counts.epic),
        legendary: pos(counts.legendary),
    }
}

/// The checked-in yaml stores rarity strength as fractions (0.06 = 6%).
/// `heart-domain` stores the same numbers as percent points.
fn rarity_points(factors: &crate::economy::RarityFactors) -> RarityMap {
    let values = [factors.common, factors.rare, factors.epic, factors.legendary];
    let max = values.into_iter().fold(0.0_f64, f64::max);
    let convert = |value: f64| -> u32 {
        let scaled = if max <= 1.0 { value * 100.0 } else { value };
        if scaled.is_finite() && scaled > 0.0 {
            scaled.round() as u32
        } else {
            0
        }
    };
    RarityMap {
        common: convert(factors.common),
        rare: convert(factors.rare),
        epic: convert(factors.epic),
        legendary: convert(factors.legendary),
    }
}

pub fn fresh_rng() -> SplitMix64 {
    let (high, low) = uuid::Uuid::new_v4().as_u64_pair();
    let clock = chrono::Utc::now().timestamp_micros() as u64;
    SplitMix64::seed_from_u64(high ^ low.rotate_left(17) ^ clock)
}

pub fn open_with_rng(
    pool: &[PoolCard],
    owned: &HashSet<String>,
    pity: PityState,
    genre: Option<&str>,
    cfg: &Config,
    kind: &PackKind,
    rng: &mut impl DomainRng,
) -> Result<PackOpen, DomainError> {
    open_pack(pool, owned, pity, genre, rng, cfg, kind)
}

pub fn day_number(date: NaiveDate) -> i64 {
    i64::from(date.num_days_from_ce())
}

pub fn date_from_day(day: i64) -> Option<NaiveDate> {
    i32::try_from(day).ok().and_then(NaiveDate::from_num_days_from_ce_opt)
}

pub fn today() -> NaiveDate {
    chrono::Utc::now().date_naive()
}

pub fn parse_rarity(value: &str) -> Rarity {
    match value {
        "rare" => Rarity::Rare,
        "epic" => Rarity::Epic,
        "legendary" => Rarity::Legendary,
        _ => Rarity::Common,
    }
}

pub fn rarity_name(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Common => "common",
        Rarity::Rare => "rare",
        Rarity::Epic => "epic",
        Rarity::Legendary => "legendary",
    }
}

pub fn parse_level(value: &str) -> MasteryLevel {
    match value {
        "recognized" => MasteryLevel::Recognized,
        "known" => MasteryLevel::Known,
        "master" => MasteryLevel::Master,
        _ => MasteryLevel::Seen,
    }
}

pub fn level_name(level: MasteryLevel) -> &'static str {
    match level {
        MasteryLevel::Seen => "seen",
        MasteryLevel::Recognized => "recognized",
        MasteryLevel::Known => "known",
        MasteryLevel::Master => "master",
    }
}

pub fn parse_bonus(value: &str) -> Option<BonusKind> {
    match value {
        "precise_eye" => Some(BonusKind::PreciseEye),
        "second_chance" => Some(BonusKind::SecondChance),
        "coin_percent" => Some(BonusKind::CoinPercent),
        _ => None,
    }
}

pub fn difficulty_name(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::Easier => "easier",
        Difficulty::Steady => "steady",
        Difficulty::Harder => "harder",
    }
}

pub fn parse_difficulty(value: &str) -> Difficulty {
    match value {
        "easier" => Difficulty::Easier,
        "harder" => Difficulty::Harder,
        _ => Difficulty::Steady,
    }
}

/// Bits in `cards.formats_mask` hold the domain card that has no column of its own.
pub fn pack_mask(card: &MasteryCard) -> i32 {
    let mut mask = 0i32;
    if card.other_format {
        mask |= 1;
    }
    if card.typed_author {
        mask |= 1 << 1;
    }
    if card.typed_title {
        mask |= 1 << 2;
    }
    for (index, passed) in card.interval_passed.iter().enumerate() {
        if *passed {
            mask |= 1 << (3 + index);
        }
    }
    mask |= i32::from(card.interval_index) << 8;
    mask
}

pub fn unpack_mask(mask: i32) -> (u8, [bool; 4], bool, bool, bool) {
    let interval_index = ((mask >> 8) & 7) as u8;
    let passed = [
        mask & (1 << 3) != 0,
        mask & (1 << 4) != 0,
        mask & (1 << 5) != 0,
        mask & (1 << 6) != 0,
    ];
    (
        interval_index,
        passed,
        mask & 1 != 0,
        mask & (1 << 1) != 0,
        mask & (1 << 2) != 0,
    )
}

pub fn card_from_row(
    level: &str,
    correct_days: i32,
    formats_mask: i32,
    last_correct_on: Option<NaiveDate>,
    next_review_on: Option<NaiveDate>,
    read_encyclopedia: bool,
) -> MasteryCard {
    let (interval_index, interval_passed, other_format, typed_author, typed_title) =
        unpack_mask(formats_mask);
    MasteryCard {
        acquired: true,
        level: parse_level(level),
        credited_days: correct_days.max(0) as u32,
        last_credit_day: last_correct_on.map(day_number),
        interval_index,
        due_day: next_review_on.map(day_number),
        interval_passed,
        other_format,
        typed_author,
        typed_title,
        read_encyclopedia,
    }
}

pub fn interval_days(card: &MasteryCard, cfg: &Config) -> i32 {
    cfg.mastery
        .intervals_days
        .get(card.interval_index as usize)
        .copied()
        .unwrap_or(0) as i32
}

pub fn advance_mastery(card: MasteryCard, event: MasteryEvent, today: NaiveDate, cfg: &Config) -> MasteryCard {
    apply_mastery(card, event, day_number(today), cfg)
}

pub fn review(format: AnswerFormat, typed_author: bool, typed_title: bool) -> MasteryEvent {
    MasteryEvent::Correct(Review {
        format,
        typed_author,
        typed_title,
    })
}

pub fn refreshed(state: EnergyState, now: i64, cfg: &Config) -> EnergyState {
    energy_at(state, now, cfg)
}

pub fn spend(state: EnergyState, now: i64, cfg: &Config) -> EnergySpend {
    try_spend(state, now, cfg)
}

pub fn spend_cost(state: EnergyState, now: i64, cost: u32, cfg: &Config) -> EnergySpend {
    try_spend_cost(state, now, cost, cfg)
}

pub fn showcase(slots: &[ShowcaseSlot], cfg: &Config) -> heart_domain::museum::ShowcaseBonuses {
    resolve_showcase(slots, cfg).unwrap_or(heart_domain::museum::ShowcaseBonuses {
        slots: Vec::new(),
        coin_fraction: 0.0,
        coin_fraction_by_genre: Vec::new(),
        precise_eye: false,
        second_chance_genres: Vec::new(),
    })
}

pub fn with_museum(coins: u32, genre: &str, bonuses: &heart_domain::museum::ShowcaseBonuses) -> u32 {
    coins_with_museum_bonus(coins, genre, bonuses)
}

pub fn nickname_allowed(nickname: &str) -> Result<(), String> {
    let trimmed = nickname.trim();
    let chars = trimmed.chars().count();
    if !(3..=24).contains(&chars) {
        return Err("nickname must be 3 to 24 characters".into());
    }
    if !trimmed
        .chars()
        .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err("nickname may use letters, numbers, _ and -".into());
    }
    let folded = trimmed.to_lowercase().replace('ё', "е");
    for word in BLOCKED {
        if folded == *word || (word.chars().count() >= 4 && folded.contains(word)) {
            return Err("nickname is not available".into());
        }
    }
    Ok(())
}

const BLOCKED: &[&str] = &[
    "admin",
    "administrator",
    "curator",
    "moderator",
    "support",
    "official",
    "heartgallery",
    "system",
    "fuck",
    "shit",
    "bitch",
    "nigger",
    "nigga",
    "faggot",
    "хуй",
    "пизд",
    "бляд",
    "ебан",
];

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use heart_domain::{MasteryEvent, PackKind, PityState, ScriptedRng};

    fn cfg() -> Config {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/economy.v1.yaml");
        let text = std::fs::read_to_string(path).expect("economy yaml");
        let economy: Economy = serde_yaml::from_str(&text).expect("parse economy");
        to_config(&economy)
    }

    #[test]
    fn pity_pack_uses_heart_domain_rng() {
        let cfg = cfg();
        assert_eq!(cfg.pity.epic_every, 6);
        assert_eq!(cfg.pity.legend_every, 25);
        assert_eq!(cfg.duplicate_shards(Rarity::Common), 5);
        assert_eq!(cfg.duplicate_shards(Rarity::Legendary), 150);
        assert_eq!(cfg.bonus.rarity_percent.get(Rarity::Legendary), 6);
        let pool = vec![
            PoolCard::new("c", "impressionism", Rarity::Common),
            PoolCard::new("e", "impressionism", Rarity::Epic),
            PoolCard::new("l", "impressionism", Rarity::Legendary),
        ];
        let mut rng = ScriptedRng::always(0);
        let opened = open_with_rng(
            &pool,
            &HashSet::new(),
            PityState {
                packs_since_epic: 5,
                packs_since_legend: 0,
            },
            Some("impressionism"),
            &cfg,
            &PackKind::Genre,
            &mut rng,
        )
        .expect("open");
        assert!(!opened.cards.is_empty());
        assert!(opened.cards.iter().any(|card| card.rarity.is_epic_or_better()));
        assert_eq!(opened.pity.packs_since_epic, 0);
        assert_eq!(opened.coin_cost, 250);

        let mut rng = ScriptedRng::always(0);
        let legend = open_with_rng(
            &pool,
            &HashSet::new(),
            PityState {
                packs_since_epic: 0,
                packs_since_legend: 24,
            },
            Some("impressionism"),
            &cfg,
            &PackKind::Genre,
            &mut rng,
        )
        .expect("legend pity");
        assert!(legend.cards.iter().any(|card| card.rarity == Rarity::Legendary));
        assert_eq!(legend.pity.packs_since_legend, 0);
        assert_eq!(legend.pity.packs_since_epic, 0);
    }

    #[test]
    fn mastery_two_days_reaches_recognized() {
        let cfg = cfg();
        let card = advance_mastery(MasteryCard::unseen(), MasteryEvent::Acquired, date(10_000), &cfg);
        let card = advance_mastery(
            card,
            review(AnswerFormat::Genre, false, false),
            date(10_000),
            &cfg,
        );
        assert_eq!(card.level, MasteryLevel::Seen);
        let card = advance_mastery(
            card,
            review(AnswerFormat::Genre, false, false),
            date(10_005),
            &cfg,
        );
        assert_eq!(card.level, MasteryLevel::Recognized);
        let wrong = advance_mastery(card, MasteryEvent::Wrong, date(10_006), &cfg);
        assert_eq!(wrong.level, MasteryLevel::Seen);
    }

    fn date(day: i32) -> NaiveDate {
        NaiveDate::from_num_days_from_ce_opt(day).unwrap()
    }

    #[test]
    fn nickname_blocklist_rejects_curator() {
        assert!(nickname_allowed("curator").is_err());
        assert!(nickname_allowed("ok_name").is_ok());
        assert!(nickname_allowed("ab").is_err());
    }
}
