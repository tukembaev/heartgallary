//! Coin and shard grants. Free practice pays nothing here; mastery is a
//! separate call the server still makes.

use crate::config::Config;
use crate::difficulty::Difficulty;

/// Quiz coins for one correct answer, before author/title bonuses and before
/// the fast-answer curve.
///
/// Easier pays `quiz_min`, Harder pays `quiz_max`, Steady pays the integer
/// midpoint `(min + max) / 2` (8 with the v1 table of 6 and 10). Odd-one-out's
/// 8–10 band is this same table: pass Steady or Harder. There is not a second
/// coin table per mode.
pub fn quiz_coins(difficulty: Difficulty, cfg: &Config) -> u32 {
    match difficulty {
        Difficulty::Easier => cfg.coins.quiz_min,
        Difficulty::Harder => cfg.coins.quiz_max,
        Difficulty::Steady => cfg.coins.quiz_min.saturating_add(cfg.coins.quiz_max) / 2,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DailyGrant {
    pub coins: u32,
    pub shards: u32,
    /// Added fraction, not including the base. 0.5 means +50%.
    pub streak_bonus: f64,
}

/// Daily painting reward.
///
/// Both coins and shards are multiplied by the streak. The bonus is
/// `min(streak_cap, streak_step * extra_days)` where `extra_days` is
/// `consecutive_days - 1`. Day 1 (and a 0 passed by mistake) pays the base
/// 30 coins and 10 shards. Each further consecutive day adds one step, and
/// the default cap of +50% is reached on day 6. The multiplier is applied in
/// thousandths so 0.1 does not drift.
pub fn daily_painting_reward(consecutive_days: u32, cfg: &Config) -> DailyGrant {
    let extra_days = consecutive_days.saturating_sub(1);
    let step_millis = (cfg.coins.streak_step * 1000.0).round().max(0.0) as u32;
    let cap_millis = (cfg.coins.streak_cap * 1000.0).round().max(0.0) as u32;
    let bonus_millis = step_millis.saturating_mul(extra_days).min(cap_millis);
    let scale = 1000 + bonus_millis;
    DailyGrant {
        coins: scale_thousandths(cfg.coins.daily_painting, scale),
        shards: scale_thousandths(cfg.coins.daily_shards, scale),
        streak_bonus: f64::from(bonus_millis) / 1000.0,
    }
}

fn scale_thousandths(base: u32, scale: u32) -> u32 {
    let scaled = u64::from(base) * u64::from(scale);
    ((scaled + 500) / 1000) as u32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BonusCoins {
    pub author: u32,
    pub title: u32,
    pub total: u32,
}

/// Author `+3` and title `+5`, each multiplied by `famous_bonus_factor` when
/// the work is famous. Halves round half away from zero (3 × 0.5 → 2, 5 × 0.5 → 3).
/// The base quiz coins are not halved.
pub fn author_title_bonus(
    author_correct: bool,
    title_correct: bool,
    famous: bool,
    cfg: &Config,
) -> BonusCoins {
    let factor = if famous {
        cfg.coins.famous_bonus_factor
    } else {
        1.0
    };
    let author = if author_correct {
        scale_factor(cfg.coins.author_bonus, factor)
    } else {
        0
    };
    let title = if title_correct {
        scale_factor(cfg.coins.title_bonus, factor)
    } else {
        0
    };
    BonusCoins {
        author,
        title,
        total: author.saturating_add(title),
    }
}

fn scale_factor(amount: u32, factor: f64) -> u32 {
    if amount == 0 || factor == 0.0 {
        return 0;
    }
    let scaled = (f64::from(amount) * factor).round();
    if !scaled.is_finite() || scaled <= 0.0 {
        0
    } else if scaled >= u32::MAX as f64 {
        u32::MAX
    } else {
        scaled as u32
    }
}

/// Flat onboarding grant (`onboarding_total`, 100). This is not the quiz rate.
/// The caller posts it once; a repeated ledger key will not pay it again.
pub fn onboarding_coins(cfg: &Config) -> u32 {
    cfg.coins.onboarding_total
}

/// A work is famous at `famous_sitelinks` Wikipedia sitelinks or more.
pub fn is_famous(sitelink_count: u32, cfg: &Config) -> bool {
    cfg.is_famous(sitelink_count)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeReward {
    pub shards: u32,
    pub views_remainder: u32,
    /// Views that did not count because the daily shard cap was already met.
    pub views_refused: u32,
    pub cap_reached: bool,
}

/// One shard per `swipe_views_per_shard` views, and at most
/// `swipe_shards_daily_cap` shards per day.
///
/// Views past the cap are refused and are not banked for tomorrow. A remainder
/// that already existed when the cap was hit is kept, but new views are not
/// added to it.
pub fn swipe_exploration(
    views_remainder_before: u32,
    new_views: u32,
    shards_already_today: u32,
    cfg: &Config,
) -> SwipeReward {
    let cap = cfg.coins.swipe_shards_daily_cap;
    let per = cfg.coins.swipe_views_per_shard.max(1);
    let reward = cfg.coins.swipe_shard_reward;
    if shards_already_today >= cap || reward == 0 {
        return SwipeReward {
            shards: 0,
            views_remainder: views_remainder_before,
            views_refused: new_views,
            cap_reached: shards_already_today >= cap,
        };
    }
    let room = cap - shards_already_today;
    let total_views = views_remainder_before.saturating_add(new_views);
    let groups = total_views / per;
    let affordable = room / reward;
    let paid_groups = groups.min(affordable);
    let shards = paid_groups.saturating_mul(reward);
    let consumed = paid_groups.saturating_mul(per);
    let hit_cap = paid_groups < groups;
    let (views_remainder, views_refused) = if hit_cap {
        (0, total_views.saturating_sub(consumed))
    } else {
        (total_views - consumed, 0)
    };
    SwipeReward {
        shards,
        views_remainder,
        views_refused,
        cap_reached: shards_already_today.saturating_add(shards) >= cap,
    }
}

/// An answer completed in strictly less than `fast_answer_ms` (1500).
pub fn is_fast_answer(elapsed_ms: u64, cfg: &Config) -> bool {
    elapsed_ms < cfg.fast_answer_ms
}

/// Shrinks a coin reward when recent answers were fast.
///
/// Curve: counts 0, 1, and 2 stay at 1. Each fast answer after the second
/// multiplies by 0.85 (`0.85^(n - 2)`). The factor never falls below 0.25.
/// [`scale_coins`] then rounds `base * factor` and, if `base > 0`, never
/// returns 0.
pub fn farm_factor(recent_fast_count: u32) -> f64 {
    if recent_fast_count <= 2 {
        1.0
    } else {
        0.85_f64.powi((recent_fast_count - 2) as i32).max(0.25)
    }
}

/// Apply [`farm_factor`]. A due coin reward stays at least 1. A zero base stays 0.
pub fn scale_coins(base: u32, factor: f64) -> u32 {
    if base == 0 {
        return 0;
    }
    let scaled = (f64::from(base) * factor).round();
    if !scaled.is_finite() || scaled < 1.0 {
        1
    } else if scaled >= u32::MAX as f64 {
        u32::MAX
    } else {
        scaled as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnswerPayout {
    pub coins: u32,
    pub shards: u32,
    pub fast: bool,
    pub farm_factor: f64,
    /// Pass true when [`crate::try_spend`] returned free practice.
    pub free_practice: bool,
}

/// Settle one quiz answer.
///
/// Coins are the quiz base plus author and title bonuses, then [`farm_factor`].
/// A quiz answer does not itself grant shards (those come from the daily
/// painting, duplicates, and swipes). Free practice yields zero coins and
/// zero shards even if the answer was correct; the caller still updates mastery.
/// `recent_fast_count` is the caller's window, including this answer when it
/// was fast.
pub fn settle_quiz(
    quiz_coins: u32,
    author_coins: u32,
    title_coins: u32,
    free_practice: bool,
    elapsed_ms: u64,
    recent_fast_count: u32,
    cfg: &Config,
) -> AnswerPayout {
    let fast = is_fast_answer(elapsed_ms, cfg);
    let factor = farm_factor(recent_fast_count);
    if free_practice {
        return AnswerPayout {
            coins: 0,
            shards: 0,
            fast,
            farm_factor: factor,
            free_practice: true,
        };
    }
    let base = quiz_coins
        .saturating_add(author_coins)
        .saturating_add(title_coins);
    AnswerPayout {
        coins: scale_coins(base, factor),
        shards: 0,
        fast,
        farm_factor: factor,
        free_practice: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::load_config_from_str;

    fn cfg() -> Config {
        load_config_from_str(include_str!("../tests/fixtures/economy.v1.yaml")).unwrap()
    }

    #[test]
    fn quiz_coins_span_the_configured_range() {
        let cfg = cfg();
        assert_eq!(quiz_coins(Difficulty::Easier, &cfg), 6);
        assert_eq!(quiz_coins(Difficulty::Steady, &cfg), 8);
        assert_eq!(quiz_coins(Difficulty::Harder, &cfg), 10);
    }

    #[test]
    fn streak_bonus_steps_and_caps_both_currencies() {
        let cfg = cfg();
        let first = daily_painting_reward(1, &cfg);
        assert_eq!((first.coins, first.shards), (30, 10));
        assert!(first.streak_bonus.abs() < 1e-12);
        let second = daily_painting_reward(2, &cfg);
        assert_eq!((second.coins, second.shards), (33, 11));
        let capped = daily_painting_reward(6, &cfg);
        assert_eq!((capped.coins, capped.shards), (45, 15));
        assert!((capped.streak_bonus - 0.5).abs() < 1e-12);
        let still = daily_painting_reward(40, &cfg);
        assert_eq!((still.coins, still.shards), (45, 15));
        assert_eq!(daily_painting_reward(0, &cfg).coins, 30);
    }

    #[test]
    fn famous_bonuses_are_halved_and_onboarding_is_flat() {
        let cfg = cfg();
        let full = author_title_bonus(true, true, false, &cfg);
        assert_eq!((full.author, full.title, full.total), (3, 5, 8));
        let famous = author_title_bonus(true, true, true, &cfg);
        assert_eq!((famous.author, famous.title, famous.total), (2, 3, 5));
        assert_eq!(onboarding_coins(&cfg), 100);
        assert!(!is_famous(19, &cfg));
        assert!(is_famous(20, &cfg));
    }

    #[test]
    fn swipe_pays_one_shard_per_ten_views_until_the_cap() {
        let cfg = cfg();
        let first = swipe_exploration(0, 25, 0, &cfg);
        assert_eq!(first.shards, 2);
        assert_eq!(first.views_remainder, 5);
        assert_eq!(first.views_refused, 0);

        let near_cap = swipe_exploration(0, 40, 8, &cfg);
        assert_eq!(near_cap.shards, 2);
        assert_eq!(near_cap.views_remainder, 0);
        assert_eq!(near_cap.views_refused, 20);
        assert!(near_cap.cap_reached);

        let refused = swipe_exploration(5, 30, 10, &cfg);
        assert_eq!(refused.shards, 0);
        assert_eq!(refused.views_remainder, 5);
        assert_eq!(refused.views_refused, 30);
        assert!(refused.cap_reached);
    }

    #[test]
    fn fast_answers_shrink_coins_but_not_to_zero_and_free_practice_pays_nothing() {
        let cfg = cfg();
        assert!(is_fast_answer(1499, &cfg));
        assert!(!is_fast_answer(1500, &cfg));
        assert!((farm_factor(0) - 1.0).abs() < 1e-12);
        assert!((farm_factor(2) - 1.0).abs() < 1e-12);
        assert!((farm_factor(3) - 0.85).abs() < 1e-12);
        assert!((farm_factor(40) - 0.25).abs() < 1e-12);
        assert_eq!(scale_coins(1, 0.25), 1);
        assert_eq!(scale_coins(0, 0.25), 0);

        let farmed = settle_quiz(6, 0, 0, false, 2_000, 40, &cfg);
        assert!(farmed.coins >= 1);
        assert_eq!(farmed.shards, 0);
        assert!(!farmed.fast);

        let free = settle_quiz(10, 3, 5, true, 100, 0, &cfg);
        assert_eq!(free.coins, 0);
        assert_eq!(free.shards, 0);
        assert!(free.free_practice);
        assert!(free.fast);
    }
}
