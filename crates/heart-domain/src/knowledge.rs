//! Style knowledge levels and the mastery XP attached to them.
//!
//! `reference_xp` is the larger of the published path's node XP and
//! `knowledge.min_reference_xp`. Ranked answer XP (`knowledge.answer_xp`) is
//! left for the API to grant; this module only exposes the config field.

use crate::config::Config;
use crate::mastery::MasteryLevel;

/// `max(published_node_xp, knowledge.min_reference_xp)`.
///
/// `published_node_xp` is the caller's sum of XP on published path nodes.
pub fn reference_xp(published_node_xp: u32, cfg: &Config) -> u32 {
    published_node_xp.max(cfg.knowledge.min_reference_xp)
}

/// Highest level in 1–10 whose `fraction * reference_xp` is still `<= xp`.
///
/// Level 1 is the first fraction, which config validation requires to be 0,
/// so 0 XP is level 1. The level caps at 10. Comparison allows a millionth
/// of an XP of float error so a fraction such as 0.05 does not miss an
/// exact boundary.
pub fn level_for(xp: u32, reference_xp: u32, cfg: &Config) -> u8 {
    let mut level = 1u8;
    for (index, fraction) in cfg.knowledge.level_fractions.iter().take(10).enumerate() {
        if reaches(xp, *fraction, reference_xp) {
            level = (index as u8) + 1;
        } else {
            break;
        }
    }
    level
}

fn reaches(xp: u32, fraction: f64, reference_xp: u32) -> bool {
    if !fraction.is_finite() {
        return false;
    }
    if fraction <= 0.0 {
        return true;
    }
    let need = fraction * f64::from(reference_xp);
    f64::from(xp) + 1e-6 >= need
}

/// Configured XP for reaching one mastery tier.
///
/// [`MasteryLevel::Recognized`] is «Узнал», [`MasteryLevel::Known`] is
/// «Знаю», and [`MasteryLevel::Master`] is «Мастер». Seen awards nothing.
pub fn mastery_xp_for(level: MasteryLevel, cfg: &Config) -> u32 {
    match level {
        MasteryLevel::Seen => 0,
        MasteryLevel::Recognized => cfg.knowledge.mastery_xp.recognized,
        MasteryLevel::Known => cfg.knowledge.mastery_xp.known,
        MasteryLevel::Master => cfg.knowledge.mastery_xp.master,
    }
}

/// XP granted when mastery rises from `before` to `after`.
///
/// Each tier strictly above `before` and at or below `after` is awarded, so
/// a jump sums the tiers it crossed. A drop or a repeat awards 0.
pub fn mastery_xp_gain(before: MasteryLevel, after: MasteryLevel, cfg: &Config) -> u32 {
    if after <= before {
        return 0;
    }
    let mut total = 0u32;
    for level in [MasteryLevel::Recognized, MasteryLevel::Known, MasteryLevel::Master] {
        if level > before && level <= after {
            total = total.saturating_add(mastery_xp_for(level, cfg));
        }
    }
    total
}
