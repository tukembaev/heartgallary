//! Versioned economy tables. Balance changes by editing YAML, not by a release.
//!
//! [`load_config_from_str`] accepts the v2 document stored in
//! `tests/fixtures/economy.v1.yaml`. Hunt weights and swipe shard grants are
//! gone. Access depth, style price, collection points, melt, knowledge, and
//! offer prices are config, not constants in the rules.

use crate::error::DomainError;
use crate::mastery::MasteryLevel;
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
    #[serde(default)]
    pub shards: u32,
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
    #[serde(default)]
    pub shards: u32,
}

/// Experience, energy, and pass marks for the three node kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PathCfg {
    pub lesson: LessonCfg,
    pub practice: ScoredCfg,
    pub exam: ScoredCfg,
    /// Coins and shards for finishing a style path. Omitted documents use the defaults.
    #[serde(default)]
    pub completion: CompletionCfg,
}

impl Default for PathCfg {
    fn default() -> Self {
        Self {
            lesson: LessonCfg {
                energy: 0,
                xp: 20,
                coins: 40,
                shards: 10,
            },
            practice: ScoredCfg {
                energy: 2,
                xp: 40,
                pass_percent: 70,
                coins: 80,
                shards: 15,
            },
            exam: ScoredCfg {
                energy: 6,
                xp: 150,
                pass_percent: 80,
                coins: 240,
                shards: 40,
            },
            completion: CompletionCfg::default(),
        }
    }
}

/// `clamp(sections * coins_per_section, coins_min, coins_max)` plus a flat shard grant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletionCfg {
    pub coins_per_section: u32,
    pub coins_min: u32,
    pub coins_max: u32,
    pub shards: u32,
}

impl Default for CompletionCfg {
    fn default() -> Self {
        Self {
            coins_per_section: 1250,
            coins_min: 1250,
            coins_max: 7000,
            shards: 300,
        }
    }
}

/// Knowledge depth required for each rarity, from 1 to 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessCfg {
    pub depth_by_rarity: RarityMap,
}

impl Default for AccessCfg {
    fn default() -> Self {
        Self {
            depth_by_rarity: RarityMap {
                common: 3,
                rare: 7,
                epic: 9,
                legendary: 10,
            },
        }
    }
}

/// Coin price of opening one style. Calibration spends this as whole packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleCfg {
    pub coin_price: u32,
}

impl Default for StyleCfg {
    fn default() -> Self {
        Self { coin_price: 5000 }
    }
}

/// How many Monte Carlo trials define a style threshold, and when that
/// threshold is a fair gamble.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationCfg {
    pub trials: u32,
    /// Nearest-rank percentile, 0 through 100. 25 is the lower quartile.
    pub percentile: u32,
    pub viable_min: f64,
    pub viable_max: f64,
}

impl Default for CalibrationCfg {
    fn default() -> Self {
        Self {
            trials: 2000,
            percentile: 25,
            viable_min: 0.6,
            viable_max: 0.85,
        }
    }
}

/// Collection points and the calibration window.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointsCfg {
    pub by_rarity: RarityMap,
    pub calibration: CalibrationCfg,
}

impl Default for PointsCfg {
    fn default() -> Self {
        Self {
            by_rarity: RarityMap {
                common: 1,
                rare: 5,
                epic: 15,
                legendary: 40,
            },
            calibration: CalibrationCfg::default(),
        }
    }
}

/// Extra copies required to melt into the next rarity.
///
/// Commons melt into a rare. Rares melt into an epic. Legendary is not a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeltRecipes {
    pub common_extras: u32,
    pub rare_extras: u32,
}

impl Default for MeltRecipes {
    fn default() -> Self {
        Self {
            common_extras: 10,
            rare_extras: 5,
        }
    }
}

/// Dismantle yields, craft prices, and melt recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeltCfg {
    pub dismantle_shards: RarityMap,
    pub craft_shards: RarityMap,
    /// Cards of the style at [`Self::legendary_craft_mastery`] required to craft a legendary.
    pub legendary_craft_known: u32,
    /// «Знаю» unless the document names another mastery tier.
    #[serde(default = "default_craft_mastery")]
    pub legendary_craft_mastery: MasteryLevel,
    pub recipes: MeltRecipes,
}

fn default_craft_mastery() -> MasteryLevel {
    MasteryLevel::Known
}

impl Default for MeltCfg {
    fn default() -> Self {
        Self {
            dismantle_shards: RarityMap {
                common: 5,
                rare: 15,
                epic: 50,
                legendary: 150,
            },
            craft_shards: RarityMap {
                common: 30,
                rare: 100,
                epic: 300,
                legendary: 900,
            },
            legendary_craft_known: 10,
            legendary_craft_mastery: MasteryLevel::Known,
            recipes: MeltRecipes::default(),
        }
    }
}

/// XP for rising to «Узнал», «Знаю», and «Мастер».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasteryXpCfg {
    /// [`crate::MasteryLevel::Recognized`], «Узнал».
    pub recognized: u32,
    /// [`crate::MasteryLevel::Known`], «Знаю».
    pub known: u32,
    /// [`crate::MasteryLevel::Master`], «Мастер».
    pub master: u32,
}

impl Default for MasteryXpCfg {
    fn default() -> Self {
        Self {
            recognized: 5,
            known: 15,
            master: 40,
        }
    }
}

/// Reference XP, level fractions, and mastery awards.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeCfg {
    pub min_reference_xp: u32,
    pub mastery_xp: MasteryXpCfg,
    /// Granted by the API for one ranked correct answer. Not applied here.
    pub answer_xp: u32,
    /// Ten fractions, level 1 through 10. The first is 0. The last may exceed 1.
    pub level_fractions: Vec<f64>,
}

impl Default for KnowledgeCfg {
    fn default() -> Self {
        Self {
            min_reference_xp: 1200,
            mastery_xp: MasteryXpCfg::default(),
            answer_xp: 1,
            level_fractions: default_level_fractions(),
        }
    }
}

fn default_level_fractions() -> Vec<f64> {
    vec![0.0, 0.05, 0.12, 0.22, 0.35, 0.5, 0.7, 0.9, 1.1, 1.4]
}

/// Startup offer prices, in coins, by rarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffersCfg {
    pub prices: RarityMap,
}

impl Default for OffersCfg {
    fn default() -> Self {
        Self {
            prices: RarityMap {
                common: 100,
                rare: 200,
                epic: 400,
                legendary: 800,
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

/// Full v2 economy. Construct it with [`load_config_from_str`].
///
/// Sections added in v2 default when an older document omits them. A present
/// section with a zero or out-of-range economy value is rejected.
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
    pub mastery: MasteryCfg,
    pub bonus: BonusCfg,
    pub accuracy_target: AccuracyTarget,
    /// An answer faster than this many milliseconds is flagged as fast.
    pub fast_answer_ms: u64,
    /// A work is famous when its Wikipedia sitelink count is at least this.
    pub famous_sitelinks: u32,
    /// Path experience, energy, and the completion grant.
    #[serde(default)]
    pub paths: PathCfg,
    /// Artwork baskets. Older documents omit this and receive the defaults.
    #[serde(default)]
    pub unlocks: UnlockCfg,
    /// Shared daily quests. Rewards are coins and shards, never energy.
    #[serde(default)]
    pub quests: QuestsCfg,
    /// Depth required before knowledge alone opens an artwork.
    #[serde(default)]
    pub access: AccessCfg,
    /// Coin price of one style. Calibration spends it as whole genre packs.
    #[serde(default)]
    pub style: StyleCfg,
    /// Collection points and the calibration window.
    #[serde(default)]
    pub points: PointsCfg,
    /// Dismantle yields, craft prices, and melt recipes.
    #[serde(default)]
    pub melt: MeltCfg,
    /// Knowledge curve and mastery XP.
    #[serde(default)]
    pub knowledge: KnowledgeCfg,
    /// Startup offer prices.
    #[serde(default)]
    pub offers: OffersCfg,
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

    pub fn is_famous(&self, sitelink_count: u32) -> bool {
        sitelink_count >= self.famous_sitelinks
    }
}

/// Parse and validate a v2 economy document.
///
/// Unknown fields are rejected. Weights may sum to something other than 100.
/// New sections may be omitted and then take their defaults. A zero price,
/// point value, shard yield, or an out-of-range depth or fraction is invalid.
pub fn load_config_from_str(yaml: &str) -> Result<Config, DomainError> {
    let cfg: Config = serde_yaml::from_str(yaml).map_err(|err| DomainError::ConfigParse(err.to_string()))?;
    validate(&cfg)?;
    Ok(cfg)
}

fn validate(cfg: &Config) -> Result<(), DomainError> {
    if cfg.version != 2 {
        return invalid("only economy version 2 is supported");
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
    if cfg.packs.genre_size == 0 || cfg.packs.daily_gift_size == 0 {
        return invalid("pack sizes must be at least 1");
    }
    if cfg.packs.genre_cost == 0 {
        return invalid("packs.genre_cost must be at least 1");
    }
    let odds_total = cfg.odds.total();
    if odds_total == 0 || odds_total > u64::from(u32::MAX) {
        return invalid("odds weights must sum to a positive u32");
    }
    if cfg.pity.epic_every == 0 || cfg.pity.legend_every == 0 {
        return invalid("pity intervals must be at least 1");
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
    validate_depth(cfg.access.depth_by_rarity)?;
    if cfg.style.coin_price == 0 {
        return invalid("style.coin_price must be at least 1");
    }
    require_positive_rarity("points.by_rarity", cfg.points.by_rarity)?;
    if cfg.points.calibration.trials == 0 {
        return invalid("points.calibration.trials must be at least 1");
    }
    if cfg.points.calibration.percentile > 100 {
        return invalid("points.calibration.percentile must be from 0 to 100");
    }
    check_unit_range("points.calibration.viable_min", cfg.points.calibration.viable_min)?;
    check_unit_range("points.calibration.viable_max", cfg.points.calibration.viable_max)?;
    if cfg.points.calibration.viable_min > cfg.points.calibration.viable_max {
        return invalid("points.calibration.viable_min cannot exceed viable_max");
    }
    require_positive_rarity("melt.dismantle_shards", cfg.melt.dismantle_shards)?;
    require_positive_rarity("melt.craft_shards", cfg.melt.craft_shards)?;
    if cfg.melt.legendary_craft_known == 0 {
        return invalid("melt.legendary_craft_known must be at least 1");
    }
    if cfg.melt.recipes.common_extras == 0 || cfg.melt.recipes.rare_extras == 0 {
        return invalid("melt recipe extras must be at least 1");
    }
    if cfg.knowledge.min_reference_xp == 0 {
        return invalid("knowledge.min_reference_xp must be at least 1");
    }
    if cfg.knowledge.mastery_xp.recognized == 0
        || cfg.knowledge.mastery_xp.known == 0
        || cfg.knowledge.mastery_xp.master == 0
    {
        return invalid("knowledge.mastery_xp values must be at least 1");
    }
    if cfg.knowledge.answer_xp == 0 {
        return invalid("knowledge.answer_xp must be at least 1");
    }
    validate_fractions(&cfg.knowledge.level_fractions)?;
    let completion = cfg.paths.completion;
    if completion.coins_per_section == 0 || completion.coins_min == 0 || completion.shards == 0 {
        return invalid("paths.completion coins and shards must be at least 1");
    }
    if completion.coins_max < completion.coins_min {
        return invalid("paths.completion.coins_max cannot be below coins_min");
    }
    require_positive_rarity("offers.prices", cfg.offers.prices)?;
    Ok(())
}

fn validate_depth(map: RarityMap) -> Result<(), DomainError> {
    for rarity in Rarity::ALL {
        let depth = map.get(rarity);
        if !(1..=10).contains(&depth) {
            return invalid(format!("access.depth_by_rarity.{rarity} must be from 1 to 10"));
        }
    }
    Ok(())
}

fn require_positive_rarity(name: &str, map: RarityMap) -> Result<(), DomainError> {
    for rarity in Rarity::ALL {
        if map.get(rarity) == 0 {
            return invalid(format!("{name}.{rarity} must be at least 1"));
        }
    }
    Ok(())
}

fn validate_fractions(fractions: &[f64]) -> Result<(), DomainError> {
    if fractions.len() != 10 {
        return invalid("knowledge.level_fractions must contain exactly 10 values");
    }
    if fractions[0] != 0.0 {
        return invalid("knowledge.level_fractions must start at 0");
    }
    for pair in fractions.windows(2) {
        if !pair[0].is_finite() || !pair[1].is_finite() || pair[1] < pair[0] {
            return invalid("knowledge.level_fractions must be finite and non-decreasing");
        }
    }
    Ok(())
}

fn check_unit_range(name: &str, value: f64) -> Result<(), DomainError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return invalid(format!("{name} must be from 0 to 1"));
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
