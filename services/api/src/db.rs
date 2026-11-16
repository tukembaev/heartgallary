use std::path::Path;
use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use crate::error::{AppError, BoxError};

pub async fn connect(database_url: &str) -> Result<PgPool, BoxError> {
    let mut delay = Duration::from_millis(400);
    let mut last_error: Option<BoxError> = None;
    for attempt in 1..=12 {
        match PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(Duration::from_secs(8))
            .connect(database_url)
            .await
        {
            Ok(pool) => {
                tracing::info!(attempt, "connected to postgres");
                return Ok(pool);
            }
            Err(error) => {
                tracing::warn!(attempt, %error, "postgres is not ready");
                last_error = Some(Box::new(error));
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(Duration::from_secs(5));
            }
        }
    }
    Err(last_error.unwrap_or_else(|| Box::new(AppError::new("no connection attempts"))))
}

/// Applies `*.sql` files in lexicographic order.
///
/// `schema_migrations` is bookkeeping for this runner. Each file runs inside a
/// transaction together with the row that records it, so a failed script is
/// not marked applied. The SQL itself is repository content, wrapped in
/// `AssertSqlSafe` because sqlx 0.9 only accepts static strings otherwise.
pub async fn migrate(pool: &PgPool, dir: &Path) -> Result<(), BoxError> {
    if !dir.is_dir() {
        return Err(AppError::new(format!(
            "migrations directory not found: {}",
            dir.display()
        ))
        .into());
    }

    sqlx::raw_sql(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            filename TEXT PRIMARY KEY,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT now()
        )",
    )
    .execute(pool)
    .await?;

    let mut paths = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("sql") {
            paths.push(path);
        }
    }
    paths.sort();

    for path in paths {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| {
                AppError::new(format!("migration file name is not utf-8: {}", path.display()))
            })?
            .to_string();

        let already: Option<String> =
            sqlx::query_scalar("SELECT filename FROM schema_migrations WHERE filename = $1")
                .bind(&name)
                .fetch_optional(pool)
                .await?;
        if already.is_some() {
            tracing::info!(migration = %name, "already applied");
            continue;
        }

        let sql = std::fs::read_to_string(&path)?;
        let mut tx = pool.begin().await?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO schema_migrations (filename) VALUES ($1)")
            .bind(&name)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        tracing::info!(migration = %name, "applied");
    }

    Ok(())
}
