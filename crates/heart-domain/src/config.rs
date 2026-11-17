//! Versioned economy tables. Balance changes by editing YAML, not by a release.
//!
//! [`load_config_from_str`] accepts the v1 document stored in
//! `tests/fixtures/economy.v1.yaml`.

use crate::error::DomainError;
use crate::rarity::Rarity;
use serde::Deserialize;

/// One number per rarity. Odds are weights: they do not have to sum to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RarityMap {
    pub common: u32,
    pub rare: u32,
    pub epic: u32,
    pub legendary: u32,
}

impl RarityMap {
    pub fn get(self, rarity: Rarity) -> u32 {
        match rarity {
            Rarity::Common => self.common,
            Rarity::Rare => self.rare,
            Rarity::Epic => self.epic,
            Rarity::Legendary => self.legendary,
        }
    }

    pub fn total(self) -> u64 {
        u64::from(self.common)
            + u64::from(self.rare)
            + u64::from(self.epic)
            + u64::from(self.legendary)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnergyCfg {
    pub max: u32,
    pub regen_seconds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoinCfg {
    pub quiz_min: u32,
    pub quiz_max: u32,
    pub daily_painting: u32,
    pub daily_shards: u32,
    /// Added to the streak multiplier for each consecutive day after the first.
    pub streak_step: f64,
    /// Maximum streak multiplier (0.5 means +50%).
    pub streak_cap: f64,
    pub author_bonus: u32,
    pub title_bonus: u32,
    /// Applied only to the author and title bonuses when the work is famous.
    pub famous_bonus_factor: f64,
    /// Flat coins for finishing onboarding. Not the per-question quiz rate.
    pub onboarding_total: u32,
    pub swipe_views_per_shard: u32,
    pub swipe_shard_reward: u32,
    pub swipe_shards_daily_cap: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackCfg {
    pub genre_size: u32,
    pub genre_cost: u32,
    pub daily_gift_size: u32,
    pub trail_extra_cards: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PityCfg {
    /// Packs in a row without an epic-or-better card. The next pack contains one.
    pub epic_every: u32,
    /// Packs in a row without a legendary. The next pack contains one.
    pub legend_every: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShardCfg {
    pub duplicate: RarityMap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraftCfg {
    pub common: u32,
    pub rare: u32,
    pub epic: u32,
    pub legendary: u32,
    /// Cards in the genre at Known or Master required before a legendary craft.
    pub legend_known_required: u32,
}

impl CraftCfg {
    pub fn cost(self, rarity: Rarity) -> u32 {
        match rarity {
            Rarity::Common => self.common,
            Rarity::Rare => self.rare,
            Rarity::Epic => self.epic,
            Rarity::Legendary => self.legendary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HuntCfg {
    /// Inside one rarity, each hunt target's draw weight is multiplied by this.
    pub weight: u32,
    /// Unsuccessful genre packs before the next genre pack guarantees the target.
    pub pity: RarityMap,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasteryCfg {
    /// Spacing steps in days. Index 0 is the first step (1 day). Indexes 1 and 2
    /// are the Known gates (3 and 7). Index 3 is the Master gate (21).
    pub intervals_days: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasteryMultiplier {
    pub seen: f64,
    pub recognized: f64,
    pub known: f64,
    pub master: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BonusCfg {
    /// Cap on the sum of showcase coin-percent bonuses. 0.25 means +25%.
    pub coin_cap: f64,
    /// Base strength in percent points before the mastery multiplier.
    pub rarity_percent: RarityMap,
    pub mastery_multiplier: MasteryMultiplier,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccuracyTarget {
    pub low: f64,
    pub high: f64,
}

/// A lesson spends no energy. Coins default to zero when the document omits them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonCfg {
    pub energy: u32,
    pub xp: u32,
    #[serde(default)]
    pub coins: u32,
}

/// Practice and the section exam. `pass_percent` is the ranked threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoredCfg {
    pub energy: u32,
    pub xp: u32,
    pub pass_percent: u32,
    #[serde(default)]
    pub coins: u32,
}

/// Experience, energy, and pass marks for the three node kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathCfg {
    pub lesson: LessonCfg,
    pub practice: ScoredCfg,
    pub exam: ScoredCfg,
}

impl Default for PathCfg {
    fn default() -> Self {
        Self {
            lesson: LessonCfg {
                energy: 0,
                xp: 20,
                coins: 0,
            },
            practice: ScoredCfg {
                energy: 2,
                xp: 40,
                pass_percent: 70,
                coins: 12,
            },
            exam: ScoredCfg {
                energy: 6,
                xp: 150,
                pass_percent: 80,
                coins: 30,
            },
        }
    }
}

/// How the allocator splits a genre across baseline, lessons, exams, and the rest.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnlockCfg {
    pub lesson_min: u32,
    pub lesson_max: u32,
    pub exam_min: u32,
    pub exam_max: u32,
    pub exam_growth: f64,
    pub baseline_per_genre: u32,
    pub milestone_every_exams: u32,
    pub milestone_size: u32,
    pub shortage_shards_per_work: u32,
}

impl Default for UnlockCfg {
    fn default() -> Self {
        Self {
            lesson_min: 5,
            lesson_max: 12,
            exam_min: 20,
            exam_max: 120,
            exam_growth: 1.15,
            baseline_per_genre: 6,
            milestone_every_exams: 3,
            milestone_size: 25,
            shortage_shards_per_work: 10,
        }
    }
}

/// One shared daily quest. `chest` opens the daily gift pack instead of paying energy.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestCfg {
    pub key: String,
    pub goal: u32,
    pub coins: u32,
    pub shards: u32,
    #[serde(default)]
    pub chest: bool,
}

/// Daily quest catalog. Missing from older documents, so the default is empty.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestsCfg {
    #[serde(default)]
    pub items: Vec<QuestCfg>,
}

impl Default for QuestsCfg {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

/// Full v1 economy. Construct it with [`load_config_from_str`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    pub energy: EnergyCfg,
    pub coins: CoinCfg,
    pub packs: PackCfg,
    pub odds: RarityMap,
    pub pity: PityCfg,
    pub shards: ShardCfg,
    pub craft: CraftCfg,
    pub hunt: HuntCfg,
    pub mastery: MasteryCfg,
    pub bonus: BonusCfg,
    pub accuracy_target: AccuracyTarget,
    /// An answer faster than this many milliseconds is flagged as fast.
    pub fast_answer_ms: u64,
    /// A work is famous when its Wikipedia sitelink count is at least this.
    pub famous_sitelinks: u32,
    /// Path experience and energy. Older documents omit this and receive the defaults.
    #[serde(default)]
    pub paths: PathCfg,
    /// Artwork baskets. Older documents omit this and receive the defaults.
    #[serde(default)]
    pub unlocks: UnlockCfg,
    /// Shared daily quests. Rewards are coins and shards, never energy.
    #[serde(default)]
    pub quests: QuestsCfg,
}

impl Config {
    pub fn rarity_weight(&self, rarity: Rarity) -> u32 {
        self.odds.get(rarity)
    }

    pub fn duplicate_shards(&self, rarity: Rarity) -> u32 {
        self.shards.duplicate.get(rarity)
    }

    pub fn craft_cost(&self, rarity: Rarity) -> u32 {
        self.craft.cost(rarity)
    }

    /// Unsuccessful genre packs required before the *next* pack guarantees a hunt.
    pub fn hunt_pity_packs(&self, rarity: Rarity) -> u32 {
        self.hunt.pity.get(rarity)
    }

    pub fn is_famous(&self, sitelink_count: u32) -> bool {
        sitelink_count >= self.famous_sitelinks
    }
}

/// Parse and validate a v1 economy document.
///
/// Unknown fields are rejected. Weights may sum to something other than 100.
pub fn load_config_from_str(yaml: &str) -> Result<Config, DomainError> {
    let cfg: Config = serde_yaml::from_str(yaml).map_err(|err| DomainError::ConfigParse(err.to_string()))?;
    validate(&cfg)?;
    Ok(cfg)
}

fn validate(cfg: &Config) -> Result<(), DomainError> {
    if cfg.version != 1 {
        return invalid("only economy version 1 is supported");
    }
    if cfg.energy.max == 0 {
        return invalid("energy.max must be at least 1");
    }
    if cfg.energy.regen_seconds == 0 {
        return invalid("energy.regen_seconds must be at least 1");
    }
    if cfg.coins.quiz_min > cfg.coins.quiz_max {
        return invalid("coins.quiz_min cannot exceed quiz_max");
    }
    check_unit("coins.streak_step", cfg.coins.streak_step, true)?;
    check_unit("coins.streak_cap", cfg.coins.streak_cap, true)?;
    if !(0.0..=1.0).contains(&cfg.coins.famous_bonus_factor) {
        return invalid("coins.famous_bonus_factor must be between 0 and 1");
    }
    if cfg.coins.swipe_views_per_shard == 0 {
        return invalid("coins.swipe_views_per_shard must be at least 1");
    }
    if cfg.packs.genre_size == 0 || cfg.packs.daily_gift_size == 0 {
        return invalid("pack sizes must be at least 1");
    }
    let odds_total = cfg.odds.total();
    if odds_total == 0 || odds_total > u64::from(u32::MAX) {
        return invalid("odds weights must sum to a positive u32");
    }
    if cfg.pity.epic_every == 0 || cfg.pity.legend_every == 0 {
        return invalid("pity intervals must be at least 1");
    }
    if cfg.hunt.weight == 0 {
        return invalid("hunt.weight must be at least 1");
    }
    if cfg.mastery.intervals_days.len() != 4 {
        return invalid("mastery.intervals_days must contain exactly 4 steps");
    }
    if cfg.mastery.intervals_days.iter().any(|d| *d == 0) {
        return invalid("mastery intervals must be at least 1 day");
    }
    check_unit("bonus.coin_cap", cfg.bonus.coin_cap, true)?;
    for (name, value) in [
        ("seen", cfg.bonus.mastery_multiplier.seen),
        ("recognized", cfg.bonus.mastery_multiplier.recognized),
        ("known", cfg.bonus.mastery_multiplier.known),
        ("master", cfg.bonus.mastery_multiplier.master),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return invalid(format!("mastery multiplier {name} must be a positive finite number"));
        }
    }
    let low = cfg.accuracy_target.low;
    let high = cfg.accuracy_target.high;
    if !low.is_finite() || !high.is_finite() || !(0.0..1.0).contains(&low) || !(0.0..=1.0).contains(&high) || low >= high
    {
        return invalid("accuracy_target must satisfy 0 <= low < high <= 1");
    }
    if cfg.fast_answer_ms == 0 {
        return invalid("fast_answer_ms must be at least 1");
    }
    if cfg.paths.lesson.xp == 0 || cfg.paths.practice.xp == 0 || cfg.paths.exam.xp == 0 {
        return invalid("path experience must be at least 1");
    }
    if cfg.paths.practice.energy == 0 || cfg.paths.exam.energy == 0 {
        return invalid("practice and exam energy must be at least 1");
    }
    for (name, percent) in [
        ("practice", cfg.paths.practice.pass_percent),
        ("exam", cfg.paths.exam.pass_percent),
    ] {
        if !(1..=100).contains(&percent) {
            return invalid(format!("paths.{name}.pass_percent must be from 1 to 100"));
        }
    }
    if cfg.unlocks.lesson_min == 0 || cfg.unlocks.lesson_min > cfg.unlocks.lesson_max {
        return invalid("unlocks.lesson_min must be at least 1 and not above lesson_max");
    }
    if cfg.unlocks.exam_min == 0 || cfg.unlocks.exam_min > cfg.unlocks.exam_max {
        return invalid("unlocks.exam_min must be at least 1 and not above exam_max");
    }
    if !cfg.unlocks.exam_growth.is_finite() || cfg.unlocks.exam_growth < 1.0 {
        return invalid("unlocks.exam_growth must be a finite number of at least 1");
    }
    if cfg.unlocks.baseline_per_genre == 0 || cfg.unlocks.milestone_every_exams == 0 || cfg.unlocks.milestone_size == 0 {
        return invalid("unlock basket sizes must be at least 1");
    }
    let mut seen_quests = Vec::new();
    for quest in &cfg.quests.items {
        let key = quest.key.trim();
        if key.is_empty() || key.len() > 40 || !key.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
            return invalid("quest keys must be short ascii identifiers");
        }
        if seen_quests.iter().any(|existing: &String| existing == key) {
            return invalid(format!("duplicate quest key {key}"));
        }
        seen_quests.push(key.to_string());
        if quest.goal == 0 {
            return invalid(format!("quest {key} goal must be at least 1"));
        }
    }
    Ok(())
}

fn check_unit(name: &str, value: f64, allow_zero: bool) -> Result<(), DomainError> {
    if !value.is_finite() || value < 0.0 || (!allow_zero && value == 0.0) {
        return invalid(format!("{name} must be a non-negative finite number"));
    }
    Ok(())
}

fn invalid(message: impl Into<String>) -> Result<(), DomainError> {
    Err(DomainError::ConfigInvalid(message.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    #[test]
    fn loads_v1_fixture() {
        let cfg = fixture();
        assert_eq!(cfg.version, 1);
        assert_eq!(cfg.energy.max, 20);
        assert_eq!(cfg.energy.regen_seconds, 1800);
        assert_eq!(cfg.coins.quiz_min, 6);
        assert_eq!(cfg.coins.quiz_max, 10);
        assert_eq!(cfg.coins.daily_painting, 30);
        assert_eq!(cfg.coins.daily_shards, 10);
        assert!((cfg.coins.streak_step - 0.1).abs() < 1e-12);
        assert!((cfg.coins.streak_cap - 0.5).abs() < 1e-12);
        assert_eq!(cfg.coins.author_bonus, 3);
        assert_eq!(cfg.coins.title_bonus, 5);
        assert!((cfg.coins.famous_bonus_factor - 0.5).abs() < 1e-12);
        assert_eq!(cfg.coins.onboarding_total, 100);
        assert_eq!(cfg.coins.swipe_views_per_shard, 10);
        assert_eq!(cfg.coins.swipe_shard_reward, 1);
        assert_eq!(cfg.coins.swipe_shards_daily_cap, 10);
        assert_eq!(cfg.packs.genre_size, 5);
        assert_eq!(cfg.packs.genre_cost, 100);
        assert_eq!(cfg.packs.daily_gift_size, 2);
        assert_eq!(cfg.packs.trail_extra_cards, 2);
        assert_eq!(cfg.odds.total(), 100);
        assert_eq!(cfg.pity.epic_every, 6);
        assert_eq!(cfg.pity.legend_every, 25);
        assert_eq!(cfg.duplicate_shards(Rarity::Common), 5);
        assert_eq!(cfg.duplicate_shards(Rarity::Rare), 15);
        assert_eq!(cfg.duplicate_shards(Rarity::Epic), 50);
        assert_eq!(cfg.duplicate_shards(Rarity::Legendary), 150);
        assert_eq!(cfg.craft_cost(Rarity::Common), 30);
        assert_eq!(cfg.craft_cost(Rarity::Rare), 100);
        assert_eq!(cfg.craft_cost(Rarity::Epic), 300);
        assert_eq!(cfg.craft_cost(Rarity::Legendary), 900);
        assert_eq!(cfg.craft.legend_known_required, 10);
        assert_eq!(cfg.hunt.weight, 5);
        assert_eq!(cfg.hunt_pity_packs(Rarity::Common), 6);
        assert_eq!(cfg.hunt_pity_packs(Rarity::Rare), 10);
        assert_eq!(cfg.hunt_pity_packs(Rarity::Epic), 18);
        assert_eq!(cfg.hunt_pity_packs(Rarity::Legendary), 40);
        assert_eq!(cfg.mastery.intervals_days, vec![1, 3, 7, 21]);
        assert!((cfg.bonus.coin_cap - 0.25).abs() < 1e-12);
        assert_eq!(cfg.bonus.rarity_percent.get(Rarity::Legendary), 6);
        assert!((cfg.bonus.mastery_multiplier.recognized - 1.25).abs() < 1e-12);
        assert!((cfg.bonus.mastery_multiplier.known - 1.5).abs() < 1e-12);
        assert!((cfg.bonus.mastery_multiplier.master - 2.0).abs() < 1e-12);
        assert!((cfg.accuracy_target.low - 0.55).abs() < 1e-12);
        assert!((cfg.accuracy_target.high - 0.75).abs() < 1e-12);
        assert_eq!(cfg.fast_answer_ms, 1500);
        assert_eq!(cfg.famous_sitelinks, 20);
        assert!(!cfg.is_famous(19));
        assert!(cfg.is_famous(20));
    }

    #[test]
    fn odds_need_not_sum_to_100() {
        let mut yaml = include_str!("../tests/fixtures/economy.v1.yaml").to_string();
        yaml = yaml.replace("common: 62\n  rare: 27\n  epic: 9\n  legendary: 2", "common: 1\n  rare: 1\n  epic: 1\n  legendary: 1");
        let cfg = load_config_from_str(&yaml).unwrap();
        assert_eq!(cfg.odds.total(), 4);
    }

    #[test]
    fn rejects_unknown_version_and_garbage() {
        let mut yaml = include_str!("../tests/fixtures/economy.v1.yaml").to_string();
        yaml = yaml.replacen("version: 1", "version: 2", 1);
        assert!(matches!(
            load_config_from_str(&yaml),
            Err(DomainError::ConfigInvalid(_))
        ));
        assert!(matches!(
            load_config_from_str("version: ["),
            Err(DomainError::ConfigParse(_))
        ));
    }
}
