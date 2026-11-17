//! Energy limits how many rewarded answers a player can earn. It does not
//! block play: at zero the result is [`EnergySpend::FreePractice`].

use crate::config::Config;

/// Reconciled energy. `as_of` is the Unix second at which `amount` was last
/// fully accounted for. While below max, `now - as_of` is progress toward the
/// next point. Time spent at max is not banked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnergyState {
    pub amount: u32,
    pub as_of: i64,
}

impl EnergyState {
    pub fn new(amount: u32, as_of: i64) -> Self {
        Self { amount, as_of }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergySpend {
    /// One point was removed. The amount is never negative.
    Spent(EnergyState),
    /// After regeneration the player still has zero energy. Play continues
    /// with no coin or shard reward. This is not an error.
    FreePractice(EnergyState),
}

impl EnergySpend {
    pub fn state(self) -> EnergyState {
        match self {
            EnergySpend::Spent(state) | EnergySpend::FreePractice(state) => state,
        }
    }

    pub fn is_free_practice(self) -> bool {
        matches!(self, EnergySpend::FreePractice(_))
    }
}

/// Energy at `now` (Unix seconds).
///
/// Grants `+1` for every `regen_seconds` elapsed, capped at `energy.max`.
/// Reaching the cap discards leftover seconds, and sitting at the cap discards
/// the whole wait: the next point starts only after a spend. A clock that
/// moves backwards does not change the amount.
pub fn energy_at(state: EnergyState, now: i64, cfg: &Config) -> EnergyState {
    let max = cfg.energy.max;
    let regen = i64::from(cfg.energy.regen_seconds);
    if now < state.as_of {
        return EnergyState {
            amount: state.amount.min(max),
            as_of: state.as_of,
        };
    }
    if state.amount >= max {
        return EnergyState { amount: max, as_of: now };
    }
    let elapsed = now - state.as_of;
    let ticks = elapsed / regen;
    if ticks <= 0 {
        return EnergyState {
            amount: state.amount,
            as_of: state.as_of,
        };
    }
    let gained = u32::try_from(ticks).unwrap_or(u32::MAX);
    let amount = state.amount.saturating_add(gained);
    if amount >= max {
        EnergyState { amount: max, as_of: now }
    } else {
        EnergyState {
            amount,
            as_of: state.as_of.saturating_add(ticks.saturating_mul(regen)),
        }
    }
}

/// Spend one energy after applying regeneration.
///
/// At zero, returns [`EnergySpend::FreePractice`] and leaves the amount at
/// zero. A successful spend never goes negative.
pub fn try_spend(state: EnergyState, now: i64, cfg: &Config) -> EnergySpend {
    let refreshed = energy_at(state, now, cfg);
    if refreshed.amount == 0 {
        EnergySpend::FreePractice(refreshed)
    } else {
        EnergySpend::Spent(EnergyState {
            amount: refreshed.amount - 1,
            as_of: refreshed.as_of,
        })
    }
}

/// Spend `cost` points after regeneration.
///
/// A cost of zero leaves the bar unchanged and still counts as a spend.
/// When the bar is short of `cost`, nothing is removed and the result is
/// [`EnergySpend::FreePractice`].
pub fn try_spend_cost(state: EnergyState, now: i64, cost: u32, cfg: &Config) -> EnergySpend {
    let refreshed = energy_at(state, now, cfg);
    if cost == 0 {
        return EnergySpend::Spent(refreshed);
    }
    if refreshed.amount < cost {
        EnergySpend::FreePractice(refreshed)
    } else {
        EnergySpend::Spent(EnergyState {
            amount: refreshed.amount - cost,
            as_of: refreshed.as_of,
        })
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
    fn regenerates_one_per_interval_and_stops_at_max() {
        let cfg = cfg();
        let state = EnergyState::new(0, 0);
        assert_eq!(energy_at(state, 1799, &cfg).amount, 0);
        let one = energy_at(state, 1800, &cfg);
        assert_eq!(one.amount, 1);
        assert_eq!(one.as_of, 1800);
        let full = energy_at(state, 1800 * 25, &cfg);
        assert_eq!(full.amount, 20);
        assert_eq!(full.as_of, 1800 * 25);
    }

    #[test]
    fn does_not_bank_time_above_max() {
        let cfg = cfg();
        let capped = energy_at(EnergyState::new(20, 0), 10_000, &cfg);
        assert_eq!(capped.amount, 20);
        assert_eq!(capped.as_of, 10_000);
        let spent = try_spend(capped, 10_000, &cfg);
        let EnergySpend::Spent(after) = spent else {
            panic!("expected a spend from a full bar");
        };
        assert_eq!(after.amount, 19);
        assert_eq!(after.as_of, 10_000);
        let too_soon = energy_at(after, 11_000, &cfg);
        assert_eq!(too_soon.amount, 19, "the 10_000s spent at cap must not count");
        let next = energy_at(after, 10_000 + 1800, &cfg);
        assert_eq!(next.amount, 20);
    }

    #[test]
    fn keeps_partial_progress_below_max_and_drops_it_on_the_cap() {
        let cfg = cfg();
        let partial = energy_at(EnergyState::new(10, 0), 1_000, &cfg);
        assert_eq!(partial.amount, 10);
        assert_eq!(partial.as_of, 0);
        let ticked = energy_at(partial, 1_900, &cfg);
        assert_eq!(ticked.amount, 11);
        assert_eq!(ticked.as_of, 1_800);

        let near_cap = energy_at(EnergyState::new(19, 0), 1_900, &cfg);
        assert_eq!(near_cap.amount, 20);
        assert_eq!(near_cap.as_of, 1_900, "leftover seconds at the cap are dropped");
    }

    #[test]
    fn spend_costs_one_and_zero_is_free_practice() {
        let cfg = cfg();
        let spent = try_spend(EnergyState::new(1, 0), 0, &cfg);
        assert_eq!(spent.state().amount, 0);
        assert!(!spent.is_free_practice());

        let free = try_spend(spent.state(), 0, &cfg);
        assert!(free.is_free_practice());
        assert_eq!(free.state().amount, 0);

        let later = try_spend(free.state(), 1800, &cfg);
        assert!(!later.is_free_practice());
        assert_eq!(later.state().amount, 0);
    }

    #[test]
    fn backwards_clock_does_not_rewind_energy() {
        let cfg = cfg();
        let state = EnergyState::new(4, 500);
        let same = energy_at(state, 100, &cfg);
        assert_eq!(same.amount, 4);
        assert_eq!(same.as_of, 500);
    }
}
