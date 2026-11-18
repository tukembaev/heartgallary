mod bootstrap;
mod config;
mod cookie;
mod db;
mod economy;
mod engine;
mod error;
mod http;
mod limit;
mod mail;
mod ops;
mod state;

use crate::config::Config;
use crate::state::AppState;

#[tokio::main]
async fn main() -> Result<(), error::BoxError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tracing::info!(started_at = %chrono::Utc::now().to_rfc3339(), "heart gallery api starting");

    let settings = Config::from_env()?;
    tracing::info!(
        smtp_host = %settings.smtp_host,
        smtp_port = settings.smtp_port,
        "mail transport configured"
    );

    let pool = db::connect(&settings.database_url).await?;
    db::migrate(&pool, &settings.migrations_dir).await?;
    if let Some(path) = &settings.economy_path {
        economy::sync(&pool, path).await?;
    } else {
        tracing::info!("economy file not found; keeping the migration seed");
    }
    match &settings.admin_email {
        Some(email) => bootstrap::ensure_admin(&pool, email, &settings.admin_nick).await?,
        None => tracing::info!("ADMIN_EMAIL unset; skipping admin seed"),
    }

    let economy = economy::load_active(&pool).await?;
    let rules = engine::to_config(&economy);
    tracing::info!(
        version = rules.version,
        "game math: heart-domain (packs, mastery, rewards, energy)"
    );
    let state = AppState {
        pool,
        economy: std::sync::Arc::new(economy),
        config: std::sync::Arc::new(rules),
        limiter: std::sync::Arc::new(limit::Limiter::new()),
        session_secret: std::sync::Arc::from(settings.session_secret),
        media_dir: settings.media_dir,
        smtp_host: settings.smtp_host,
        smtp_port: settings.smtp_port,
    };
    tracing::info!(connections = state.pool.size(), "database pool ready");
    for rarity in heart_domain::Rarity::ALL {
        if !heart_domain::offer_price_is_fair(rarity, &state.config) {
            tracing::warn!(%rarity, "offer price is below the pack's expected point price");
        }
    }
    bootstrap::refresh_styles(&state).await;
    let app = http::router(state);
    let listener = tokio::net::TcpListener::bind(settings.bind).await?;
    tracing::info!(addr = %settings.bind, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "failed to listen for ctrl-c");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "failed to listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutdown signal received");
}

#[cfg(test)]
mod isolation;
