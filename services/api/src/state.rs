use std::path::PathBuf;
use std::sync::Arc;

use heart_domain::Config;
use sqlx::PgPool;

use crate::economy::Economy;
use crate::limit::Limiter;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// Active economy document. Game math reads `config`, which is derived from this.
    #[allow(dead_code)]
    pub economy: Arc<Economy>,
    pub config: Arc<Config>,
    pub limiter: Arc<Limiter>,
    pub session_secret: Arc<str>,
    pub media_dir: PathBuf,
    pub smtp_host: String,
    pub smtp_port: u16,
}
