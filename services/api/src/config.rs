use std::net::SocketAddr;
use std::path::PathBuf;

use crate::error::{AppError, BoxError};

#[derive(Debug)]
pub struct Config {
    pub database_url: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub admin_email: Option<String>,
    pub admin_nick: String,
    pub migrations_dir: PathBuf,
    pub economy_path: Option<PathBuf>,
    pub bind: SocketAddr,
    pub session_secret: String,
    pub media_dir: PathBuf,
}

impl Config {
    pub fn from_env() -> Result<Self, BoxError> {
        let database_url = std::env::var("DATABASE_URL").map_err(|_| {
            AppError::new("DATABASE_URL is required, for example postgres://heart:heart@localhost:5432/heartgallery")
        })?;

        let smtp_host = std::env::var("SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let smtp_port = match std::env::var("SMTP_PORT") {
            Ok(raw) => raw
                .parse::<u16>()
                .map_err(|_| AppError::new(format!("SMTP_PORT is not a port number: {raw}")))?,
            Err(_) => 1025,
        };

        let admin_email = match std::env::var("ADMIN_EMAIL") {
            Ok(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            }
            Err(_) => None,
        };

        let admin_nick = match std::env::var("ADMIN_NICK") {
            Ok(raw) if !raw.trim().is_empty() => raw.trim().to_string(),
            _ => "curator".to_string(),
        };

        Ok(Self {
            database_url,
            smtp_host,
            smtp_port,
            admin_email,
            admin_nick,
            migrations_dir: migrations_dir(),
            economy_path: economy_path()?,
            bind: SocketAddr::from(([0, 0, 0, 0], 8080)),
            session_secret: session_secret(),
            media_dir: media_dir(),
        })
    }
}

fn migrations_dir() -> PathBuf {
    if let Ok(raw) = std::env::var("MIGRATIONS_DIR") {
        if !raw.trim().is_empty() {
            return PathBuf::from(raw);
        }
    }
    let candidates = [
        PathBuf::from("/migrations"),
        PathBuf::from("migrations"),
        PathBuf::from("../../migrations"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migrations"),
    ];
    candidates
        .into_iter()
        .find(|path| path.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migrations"))
}

fn session_secret() -> String {
    match std::env::var("SESSION_SECRET") {
        Ok(raw) if !raw.trim().is_empty() => raw,
        _ => "heartgallery-dev-session-v1".to_string(),
    }
}

fn media_dir() -> PathBuf {
    if let Ok(raw) = std::env::var("MEDIA_DIR") {
        if !raw.trim().is_empty() {
            return PathBuf::from(raw);
        }
    }
    let candidates = [
        PathBuf::from("/data"),
        PathBuf::from("data"),
        PathBuf::from("../../data"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"),
    ];
    candidates
        .into_iter()
        .find(|path| path.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"))
}

fn economy_path() -> Result<Option<PathBuf>, BoxError> {
    if let Ok(raw) = std::env::var("ECONOMY_CONFIG") {
        if !raw.trim().is_empty() {
            let path = PathBuf::from(raw);
            if !path.is_file() {
                return Err(AppError::new(format!(
                    "ECONOMY_CONFIG does not point at a file: {}",
                    path.display()
                ))
                .into());
            }
            return Ok(Some(path));
        }
    }
    let candidates = [
        PathBuf::from("/config/economy.v1.yaml"),
        PathBuf::from("config/economy.v1.yaml"),
        PathBuf::from("../../config/economy.v1.yaml"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/economy.v1.yaml"),
    ];
    Ok(candidates.into_iter().find(|path| path.is_file()))
}
