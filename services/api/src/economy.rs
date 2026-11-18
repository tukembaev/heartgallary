use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::error::{AppError, BoxError};

/// Economy document stored in `config_releases`.
///
/// Unknown keys are ignored. A version 1 row that still contains `hunt` or
/// `coins.swipe_*` therefore still deserializes. Sections added in version 2
/// default when an older document omits them.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Economy {
    pub version: i32,
    pub energy: Energy,
    pub coins: Coins,
    pub packs: Packs,
    pub odds: RarityCounts,
    pub pity: Pity,
    pub shards: RarityCounts,
    pub craft: Craft,
    pub mastery: Mastery,
    pub bonus: Bonus,
    pub accuracy_target: AccuracyTarget,
    pub fast_answer_ms: i32,
    pub famous_sitelinks: i32,
    #[serde(default)]
    pub paths: Paths,
    #[serde(default)]
    pub unlocks: Unlocks,
    #[serde(default)]
    pub quests: Quests,
    #[serde(default)]
    pub access: Access,
    #[serde(default)]
    pub style: Style,
    #[serde(default)]
    pub points: Points,
    #[serde(default)]
    pub melt: Melt,
    #[serde(default)]
    pub knowledge: Knowledge,
    #[serde(default)]
    pub offers: Offers,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Energy {
    pub max: i32,
    pub regen_seconds: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Coins {
    pub quiz_min: i32,
    pub quiz_max: i32,
    pub daily_painting: i32,
    pub daily_shards: i32,
    pub streak_step: f64,
    pub streak_cap: f64,
    pub author_bonus: i32,
    pub title_bonus: i32,
    pub famous_bonus_factor: f64,
    pub onboarding_total: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Packs {
    pub genre_size: i32,
    pub genre_cost: i32,
    pub daily_gift_size: i32,
    pub trail_extra_cards: i32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RarityCounts {
    pub common: i32,
    pub rare: i32,
    pub epic: i32,
    pub legendary: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Pity {
    pub epic_every: i32,
    pub legend_every: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Craft {
    pub common: i32,
    pub rare: i32,
    pub epic: i32,
    pub legendary: i32,
    pub legend_known_required: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Mastery {
    pub intervals_days: Vec<i32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Bonus {
    pub coin_cap: f64,
    pub rarity_percent: RarityFactors,
    pub mastery_multiplier: MasteryMultiplier,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RarityFactors {
    pub common: f64,
    pub rare: f64,
    pub epic: f64,
    pub legendary: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MasteryMultiplier {
    pub seen: f64,
    pub recognized: f64,
    pub known: f64,
    pub master: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AccuracyTarget {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NodeEconomy {
    pub energy: i32,
    pub xp: i32,
    #[serde(default)]
    pub coins: i32,
    #[serde(default)]
    pub pass_percent: i32,
    #[serde(default)]
    pub shards: i32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PathCompletion {
    pub coins_per_section: i32,
    pub coins_min: i32,
    pub coins_max: i32,
    pub shards: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Paths {
    pub lesson: NodeEconomy,
    pub practice: NodeEconomy,
    pub exam: NodeEconomy,
    #[serde(default)]
    pub completion: PathCompletion,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            lesson: NodeEconomy {
                energy: 0,
                xp: 20,
                coins: 0,
                pass_percent: 0,
                shards: 0,
            },
            practice: NodeEconomy {
                energy: 2,
                xp: 40,
                coins: 12,
                pass_percent: 70,
                shards: 0,
            },
            exam: NodeEconomy {
                energy: 6,
                xp: 150,
                coins: 30,
                pass_percent: 80,
                shards: 0,
            },
            completion: PathCompletion::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Unlocks {
    pub lesson_min: i32,
    pub lesson_max: i32,
    pub exam_min: i32,
    pub exam_max: i32,
    pub exam_growth: f64,
    pub baseline_per_genre: i32,
    pub milestone_every_exams: i32,
    pub milestone_size: i32,
    pub shortage_shards_per_work: i32,
}

impl Default for Unlocks {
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

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuestDef {
    pub key: String,
    pub goal: i32,
    pub coins: i32,
    pub shards: i32,
    #[serde(default)]
    pub chest: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Quests {
    #[serde(default)]
    pub items: Vec<QuestDef>,
}

impl Default for Quests {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

/// How deep into a style path a card of each rarity can be studied.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Access {
    #[serde(default)]
    pub depth_by_rarity: RarityCounts,
}

/// Price of one style, in coins.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Style {
    #[serde(default)]
    pub coin_price: i32,
}

/// Collection points and the calibration window used to score them.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Points {
    #[serde(default)]
    pub by_rarity: RarityCounts,
    #[serde(default)]
    pub calibration: PointsCalibration,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PointsCalibration {
    #[serde(default)]
    pub trials: i32,
    #[serde(default)]
    pub percentile: i32,
    #[serde(default)]
    pub viable_min: f64,
    #[serde(default)]
    pub viable_max: f64,
}

/// Shard melt: dismantle yields, craft costs, and the two upgrade recipes.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Melt {
    #[serde(default)]
    pub dismantle_shards: RarityCounts,
    #[serde(default)]
    pub craft_shards: RarityCounts,
    #[serde(default)]
    pub legendary_craft_known: i32,
    #[serde(default)]
    pub recipes: MeltRecipes,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct MeltRecipes {
    #[serde(default)]
    pub common_to_rare_extras: i32,
    #[serde(default)]
    pub rare_to_epic_extras: i32,
}

/// Experience for reference answers. `mastery_xp` is Узнал / Знаю / Мастер.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Knowledge {
    #[serde(default)]
    pub min_reference_xp: i32,
    #[serde(default)]
    pub answer_xp: i32,
    #[serde(default)]
    pub mastery_xp: KnowledgeMastery,
    #[serde(default)]
    pub level_fractions: Vec<f64>,
}

/// familiar = Узнал, know = Знаю, master = Мастер.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct KnowledgeMastery {
    #[serde(default)]
    pub familiar: i32,
    #[serde(default)]
    pub know: i32,
    #[serde(default)]
    pub master: i32,
}

/// Direct-offer coin prices by rarity.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Offers {
    #[serde(default)]
    pub prices: RarityCounts,
}

/// Validates the economy file and stores version 1 or 2 in `config_releases`.
///
/// The stored version is marked active. Every other version is marked inactive.
/// Reward math stays out of this crate.
pub async fn sync(pool: &PgPool, path: &Path) -> Result<(), BoxError> {
    let text = std::fs::read_to_string(path)?;
    let parsed: Economy = serde_yaml::from_str(&text)?;
    if parsed.version != 1 && parsed.version != 2 {
        return Err(AppError::new(format!(
            "economy config version {} is not supported",
            parsed.version
        ))
        .into());
    }
    let document = serde_json::to_value(&parsed)?;
    sqlx::query(
        "WITH upserted AS (
             INSERT INTO config_releases (version, document, active)
             VALUES ($1, $2, true)
             ON CONFLICT (version) DO UPDATE
             SET document = EXCLUDED.document,
                 active = true
             RETURNING version
         )
         UPDATE config_releases
         SET active = false
         WHERE version <> (SELECT version FROM upserted)",
    )
    .bind(parsed.version)
    .bind(&document)
    .execute(pool)
    .await?;
    tracing::info!(version = parsed.version, path = %path.display(), "economy config synced");
    Ok(())
}

/// Loads the active row written by [`sync`] or by the migration seed.
pub async fn load_active(pool: &PgPool) -> Result<Economy, BoxError> {
    let document: serde_json::Value = sqlx::query_scalar(
        "SELECT document FROM config_releases WHERE active = true ORDER BY version DESC LIMIT 1",
    )
    .fetch_one(pool)
    .await?;
    let economy = serde_json::from_value(document)?;
    Ok(economy)
}

#[cfg(test)]
mod tests {
    use super::Economy;

    #[test]
    fn economy_contract_parses() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/economy.v1.yaml");
        let text = std::fs::read_to_string(&path).expect("economy yaml");
        let doc: Economy = serde_yaml::from_str(&text).expect("parse economy yaml");
        assert_eq!(doc.version, 2);
        assert_eq!(doc.energy.max, 20);
        assert_eq!(doc.energy.regen_seconds, 1800);
        assert_eq!(doc.coins.quiz_min, 15);
        assert_eq!(doc.coins.quiz_max, 25);
        assert_eq!(doc.coins.daily_painting, 75);
        assert_eq!(doc.coins.daily_shards, 25);
        assert_eq!(doc.coins.author_bonus, 8);
        assert_eq!(doc.coins.title_bonus, 12);
        assert_eq!(doc.coins.onboarding_total, 250);
        assert_eq!(doc.packs.genre_cost, 250);
        assert_eq!(doc.odds.common + doc.odds.rare + doc.odds.epic + doc.odds.legendary, 100);
        assert_eq!(doc.pity.legend_every, 25);
        assert_eq!(doc.shards.legendary, 150);
        assert_eq!(doc.craft.legendary, 900);
        assert_eq!(doc.craft.legend_known_required, 10);
        assert_eq!(doc.mastery.intervals_days, vec![1, 3, 7, 21]);
        assert_eq!(doc.bonus.mastery_multiplier.master, 2.0);
        assert_eq!(doc.accuracy_target.low, 0.55);
        assert_eq!(doc.fast_answer_ms, 1500);
        assert_eq!(doc.famous_sitelinks, 20);
        assert_eq!(doc.paths.lesson.xp, 20);
        assert_eq!(doc.paths.lesson.coins, 40);
        assert_eq!(doc.paths.lesson.shards, 10);
        assert_eq!(doc.paths.practice.coins, 80);
        assert_eq!(doc.paths.practice.shards, 15);
        assert_eq!(doc.paths.exam.coins, 240);
        assert_eq!(doc.paths.exam.shards, 40);
        assert_eq!(doc.paths.completion.coins_per_section, 1250);
        assert_eq!(doc.paths.completion.coins_min, 1250);
        assert_eq!(doc.paths.completion.coins_max, 7000);
        assert_eq!(doc.paths.completion.shards, 300);
        assert_eq!(doc.quests.items[0].coins, 38);
        assert_eq!(doc.quests.items[0].shards, 5);
        assert_eq!(doc.access.depth_by_rarity.legendary, 10);
        assert_eq!(doc.style.coin_price, 5000);
        assert_eq!(doc.points.by_rarity.epic, 15);
        assert_eq!(doc.points.calibration.trials, 2000);
        assert_eq!(doc.melt.dismantle_shards.rare, 15);
        assert_eq!(doc.melt.craft_shards.legendary, 900);
        assert_eq!(doc.melt.legendary_craft_known, 10);
        assert_eq!(doc.melt.recipes.common_to_rare_extras, 10);
        assert_eq!(doc.knowledge.min_reference_xp, 1200);
        assert_eq!(doc.knowledge.mastery_xp.familiar, 5);
        assert_eq!(doc.knowledge.mastery_xp.know, 15);
        assert_eq!(doc.knowledge.mastery_xp.master, 40);
        assert_eq!(doc.knowledge.level_fractions.len(), 10);
        assert_eq!(doc.offers.prices.common, 100);
        assert_eq!(doc.offers.prices.legendary, 800);
    }
}
