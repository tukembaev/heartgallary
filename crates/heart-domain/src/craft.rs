//! Shard crafting. This quotes a price and a yes/no; it does not spend shards
//! or insert a card. Legendary crafts also require knowledge in the genre.

use crate::config::Config;
use crate::rarity::Rarity;

/// Result of [`can_craft`]. `shard_cost` is set even when `allowed` is false,
/// so a client can show the price of a craft the player cannot yet perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftCheck {
    pub allowed: bool,
    pub shard_cost: u32,
    pub blocked_by_shards: bool,
    /// Legendary only: fewer than `legend_known_required` cards in the genre
    /// are at Known or Master. The caller counts those cards.
    pub blocked_by_knowledge: bool,
}

/// Whether `rarity` can be crafted. Does not mutate a balance.
///
/// `known_in_genre` is the number of cards in that genre at Known or Master
/// (Master counts, because it is past Known). Only legendary checks it.
/// A negative shard balance cannot pay.
pub fn can_craft(rarity: Rarity, shard_balance: i64, known_in_genre: u32, cfg: &Config) -> CraftCheck {
    let shard_cost = cfg.craft_cost(rarity);
    let blocked_by_knowledge =
        rarity == Rarity::Legendary && known_in_genre < cfg.craft.legend_known_required;
    let blocked_by_shards = shard_balance < i64::from(shard_cost);
    CraftCheck {
        allowed: !blocked_by_knowledge && !blocked_by_shards,
        shard_cost,
        blocked_by_shards,
        blocked_by_knowledge,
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
    fn prices_and_the_legendary_knowledge_gate() {
        let cfg = cfg();
        let common = can_craft(Rarity::Common, 30, 0, &cfg);
        assert!(common.allowed);
        assert_eq!(common.shard_cost, 30);

        let poor = can_craft(Rarity::Rare, 99, 50, &cfg);
        assert!(!poor.allowed);
        assert!(poor.blocked_by_shards);
        assert!(!poor.blocked_by_knowledge);
        assert_eq!(poor.shard_cost, 100);

        assert_eq!(can_craft(Rarity::Epic, 300, 0, &cfg).shard_cost, 300);

        let unlearned = can_craft(Rarity::Legendary, 900, 9, &cfg);
        assert!(!unlearned.allowed);
        assert!(unlearned.blocked_by_knowledge);
        assert!(!unlearned.blocked_by_shards);
        assert_eq!(unlearned.shard_cost, 900);

        let broke_and_unlearned = can_craft(Rarity::Legendary, 10, 0, &cfg);
        assert!(broke_and_unlearned.blocked_by_shards && broke_and_unlearned.blocked_by_knowledge);

        let ready = can_craft(Rarity::Legendary, 900, 10, &cfg);
        assert!(ready.allowed);
        assert_eq!(ready.shard_cost, 900);

        let balance = 900i64;
        let _ = can_craft(Rarity::Legendary, balance, 10, &cfg);
        assert_eq!(balance, 900, "quoting a craft does not spend shards");
    }
}
