use sqlx::PgPool;
use uuid::Uuid;

use crate::error::BoxError;

/// Ensures the configured admin exists. Safe to run on every boot.
pub async fn ensure_admin(pool: &PgPool, email: &str, nick: &str) -> Result<(), BoxError> {
    let mut tx = pool.begin().await?;
    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM auth_identities WHERE provider = 'email' AND email = $1",
    )
    .bind(email)
    .fetch_optional(&mut *tx)
    .await?;

    let user_id = if let Some(user_id) = existing {
        sqlx::query("UPDATE users SET role = 'admin' WHERE id = $1")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO profiles (user_id, nickname, is_guest)
             VALUES ($1, $2, false)
             ON CONFLICT (user_id) DO UPDATE SET is_guest = false",
        )
        .bind(user_id)
        .bind(nick)
        .execute(&mut *tx)
        .await?;
        let nick_free: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS(SELECT 1 FROM profiles WHERE nickname = $1 AND user_id <> $2)",
        )
        .bind(nick)
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
        if nick_free {
            sqlx::query("UPDATE profiles SET nickname = $1 WHERE user_id = $2")
                .bind(nick)
                .bind(user_id)
                .execute(&mut *tx)
                .await?;
        } else {
            tracing::warn!("admin nickname is taken by another profile; leaving the current nickname");
        }
        user_id
    } else {
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO users (id, role) VALUES ($1, 'admin')")
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO profiles (user_id, nickname, is_guest) VALUES ($1, $2, false)",
        )
        .bind(user_id)
        .bind(nick)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO auth_identities (id, user_id, provider, email) VALUES ($1, $2, 'email', $3)",
        )
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(email)
        .execute(&mut *tx)
        .await?;
        user_id
    };

    tx.commit().await?;
    tracing::info!(%user_id, "admin user ready");
    Ok(())
}

/// Recomputes style unlock rows that disagree with the catalog or the economy.
/// A genre with an empty pool is skipped. Startup continues if this fails.
pub async fn refresh_styles(state: &crate::state::AppState) {
    match crate::ops::refresh_calibration(state, false).await {
        Ok(updated) => tracing::info!(updated, "style calibration checked"),
        Err(error) => tracing::warn!(%error, "style calibration skipped"),
    }
}
