//! Rarity proportions and pity gaps. The 20_000-pack run always executes.
//! The million-pack run is `#[ignore]` because it is the release check:
//!
//! ```text
//! cargo test --manifest-path crates/heart-domain/Cargo.toml --release -- --ignored --nocapture
//! ```

use std::collections::HashSet;

use heart_domain::{
    load_config_from_str, open_pack, PackKind, PityState, PoolCard, Rarity, SplitMix64,
};

#[test]
fn rarity_simulation_twenty_thousand_packs() {
    run_simulation(20_000, 2.0);
}

#[test]
#[ignore]
fn rarity_simulation_one_million_packs() {
    run_simulation(1_000_000, 0.5);
}

fn run_simulation(packs: u32, tolerance_points: f64) {
    let cfg = load_config_from_str(include_str!("fixtures/economy.v1.yaml")).unwrap();
    let pool = vec![
        PoolCard::new("common", "impressionism", Rarity::Common),
        PoolCard::new("rare", "impressionism", Rarity::Rare),
        PoolCard::new("epic", "impressionism", Rarity::Epic),
        PoolCard::new("legend", "impressionism", Rarity::Legendary),
    ];
    let owned = HashSet::new();
    let mut pity = PityState::default();
    let mut rng = SplitMix64::seed_from_u64(0x4845_4152_5400_0001);
    let mut counts = [0u64; 4];
    let mut total_cards = 0u64;
    let mut epic_gap = 0u32;
    let mut legend_gap = 0u32;

    for _ in 0..packs {
        let opened = open_pack(
            &pool,
            &owned,
            pity,
            &[],
            Some("impressionism"),
            &mut rng,
            &cfg,
            &PackKind::Genre,
        )
        .expect("simulation pool can fill every slot");
        assert_eq!(opened.cards.len(), cfg.packs.genre_size as usize);
        assert_eq!(opened.coin_cost, cfg.packs.genre_cost);
        assert!(!opened.cards.is_empty());

        let epic = opened.cards.iter().any(|card| card.rarity.is_epic_or_better());
        let legend = opened.cards.iter().any(|card| card.rarity == Rarity::Legendary);
        if epic {
            epic_gap = 0;
        } else {
            epic_gap += 1;
            assert!(
                epic_gap < cfg.pity.epic_every,
                "epic-or-better gap reached {epic_gap}"
            );
        }
        if legend {
            legend_gap = 0;
        } else {
            legend_gap += 1;
            assert!(
                legend_gap < cfg.pity.legend_every,
                "legendary gap reached {legend_gap}"
            );
        }
        assert!(opened.pity.packs_since_epic < cfg.pity.epic_every);
        assert!(opened.pity.packs_since_legend < cfg.pity.legend_every);

        for card in &opened.cards {
            counts[rarity_index(card.rarity)] += 1;
            total_cards += 1;
        }
        pity = opened.pity;
    }

    let odds = [
        cfg.odds.common,
        cfg.odds.rare,
        cfg.odds.epic,
        cfg.odds.legendary,
    ];
    let weight_total = cfg.odds.total() as f64;
    println!("packs={packs} cards={total_cards}");
    for (index, rarity) in Rarity::ALL.into_iter().enumerate() {
        let percent = counts[index] as f64 / total_cards as f64 * 100.0;
        let expected = f64::from(odds[index]) / weight_total * 100.0;
        println!("{rarity}: {percent:.4}% expected {expected:.4}%");
        assert!(
            (percent - expected).abs() <= tolerance_points,
            "{rarity} was {percent:.4}%, expected {expected:.4}% ± {tolerance_points}"
        );
    }
}

fn rarity_index(rarity: Rarity) -> usize {
    match rarity {
        Rarity::Common => 0,
        Rarity::Rare => 1,
        Rarity::Epic => 2,
        Rarity::Legendary => 3,
    }
}
