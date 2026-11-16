//! User isolation and ledger idempotency against the dev database.
//!
//! Each test opens a transaction and rolls it back. Nothing is committed.
//!
//! `CARDS_FOR_USER_SQL` is the only card read used by the repository. It
//! filters `cards.user_id = $1`, so user A cannot read user B's cards.

use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::ops::{cards_for_user, post_ledger, CARDS_FOR_USER_SQL};

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://heart:heart@localhost:5432/heartgallery".to_string())
}

async fn pool() -> sqlx::PgPool {
    PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect(&database_url())
        .await
        .expect("postgres heart:heart@localhost:5432/heartgallery")
}

#[tokio::test]
async fn duplicate_idempotency_key_does_not_insert_a_second_ledger_row() {
    let pool = pool().await;
    let mut tx = pool.begin().await.unwrap();
    let user_id = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role) VALUES ($1, 'player')")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    let key = format!("test-idem-{user_id}");
    let first = post_ledger(&mut tx, user_id, "coins", 8, "answer", &key, serde_json::json!({}))
        .await
        .unwrap();
    let second = post_ledger(&mut tx, user_id, "coins", 8, "answer", &key, serde_json::json!({}))
        .await
        .unwrap();
    assert!(first);
    assert!(!second);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ledger WHERE idempotency_key = $1")
        .bind(&key)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert_eq!(count, 1, "a repeated idempotency key must not insert a second ledger row");
    let balance: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(amount), 0)::bigint FROM ledger WHERE user_id = $1 AND currency = 'coins'",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(balance, 8);
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn user_cannot_read_another_users_cards() {
    let pool = pool().await;
    let mut tx = pool.begin().await.unwrap();
    let user_a = Uuid::new_v4();
    let user_b = Uuid::new_v4();
    let source = Uuid::new_v4();
    let art_a = Uuid::new_v4();
    let art_b = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, role) VALUES ($1, 'player'), ($2, 'player')")
        .bind(user_a)
        .bind(user_b)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO sources (id, slug, museum_name) VALUES ($1, $2, 'test')")
        .bind(source)
        .bind(format!("test-{source}"))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO artworks (id, source_id, source_object_id, title_ru) VALUES \
         ($1, $3, 'a', 'A'), ($2, $3, 'b', 'B')",
    )
    .bind(art_a)
    .bind(art_b)
    .bind(source)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO cards (user_id, artwork_id, rarity) VALUES ($1, $2, 'common'), ($3, $4, 'rare')",
    )
    .bind(user_a)
    .bind(art_a)
    .bind(user_b)
    .bind(art_b)
    .execute(&mut *tx)
    .await
    .unwrap();

    let visible = cards_for_user(&mut *tx, user_a).await.unwrap();
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].artwork_id, art_a);
    assert!(visible.iter().all(|card| card.artwork_id != art_b));

    let unfiltered: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM cards WHERE artwork_id IN ($1, $2)",
    )
    .bind(art_a)
    .bind(art_b)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(unfiltered, 2, "both cards exist inside the transaction");
    assert!(
        CARDS_FOR_USER_SQL.contains("user_id = $1"),
        "card reads must filter by the session user"
    );
    tx.rollback().await.unwrap();
}
