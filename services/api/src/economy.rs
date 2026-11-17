use std::path::Path;

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::error::{AppError, BoxError};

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
    pub hunt: Hunt,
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
    pub swipe_views_per_shard: i32,
    pub swipe_shard_reward: i32,
    pub swipe_shards_daily_cap: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Packs {
    pub genre_size: i32,
    pub genre_cost: i32,
    pub daily_gift_size: i32,
    pub trail_extra_cards: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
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
pub struct Hunt {
    pub weight: i32,
    pub pity: RarityCounts,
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
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Paths {
    pub lesson: NodeEconomy,
    pub practice: NodeEconomy,
    pub exam: NodeEconomy,
}

impl Default for Paths {
    fn default() -> Self {
        Self {
            lesson: NodeEconomy {
                energy: 0,
                xp: 20,
                coins: 0,
                pass_percent: 0,
            },
            practice: NodeEconomy {
                energy: 2,
                xp: 40,
                coins: 12,
                pass_percent: 70,
            },
            exam: NodeEconomy {
                energy: 6,
                xp: 150,
                coins: 30,
                pass_percent: 80,
            },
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

/// Validates the economy file and stores version 1 in `config_releases`.
/// Reward math stays out of this crate.
pub async fn sync(pool: &PgPool, path: &Path) -> Result<(), BoxError> {
    let text = std::fs::read_to_string(path)?;
    let parsed: Economy = serde_yaml::from_str(&text)?;
    if parsed.version != 1 {
        return Err(AppError::new(format!(
            "economy config version {} is not supported",
            parsed.version
        ))
        .into());
    }
    let document = serde_json::to_value(&parsed)?;
    sqlx::query(
        "INSERT INTO config_releases (version, document, active)
         VALUES ($1, $2, true)
         ON CONFLICT (version) DO UPDATE
         SET document = EXCLUDED.document,
             active = true",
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
        assert_eq!(doc.version, 1);
        assert_eq!(doc.energy.max, 20);
        assert_eq!(doc.energy.regen_seconds, 1800);
        assert_eq!(doc.coins.quiz_min, 6);
        assert_eq!(doc.coins.quiz_max, 10);
        assert_eq!(doc.coins.onboarding_total, 100);
        assert_eq!(doc.packs.genre_cost, 100);
        assert_eq!(doc.odds.common + doc.odds.rare + doc.odds.epic + doc.odds.legendary, 100);
        assert_eq!(doc.pity.legend_every, 25);
        assert_eq!(doc.shards.legendary, 150);
        assert_eq!(doc.craft.legendary, 900);
        assert_eq!(doc.craft.legend_known_required, 10);
        assert_eq!(doc.hunt.weight, 5);
        assert_eq!(doc.hunt.pity.legendary, 40);
        assert_eq!(doc.mastery.intervals_days, vec![1, 3, 7, 21]);
        assert_eq!(doc.bonus.mastery_multiplier.master, 2.0);
        assert_eq!(doc.accuracy_target.low, 0.55);
        assert_eq!(doc.fast_answer_ms, 1500);
        assert_eq!(doc.famous_sitelinks, 20);
    }
}
