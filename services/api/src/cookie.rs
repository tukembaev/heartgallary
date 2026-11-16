use axum::http::HeaderMap;
use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub fn sha256_hex(value: &str) -> String {
    use sha2::Digest;
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn seal(secret: &str, user_id: Uuid) -> String {
    let exp = Utc::now().timestamp() + 60 * 60 * 24 * 30;
    let msg = format!("{user_id}.{exp}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("session key");
    mac.update(msg.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("{msg}.{sig}")
}

pub fn unseal(secret: &str, token: &str) -> Option<Uuid> {
    let mut parts = token.split('.');
    let id = parts.next()?;
    let exp: i64 = parts.next()?.parse().ok()?;
    let sig = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if Utc::now().timestamp() > exp {
        return None;
    }
    let msg = format!("{id}.{exp}");
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(msg.as_bytes());
    let expected = hex::decode(sig).ok()?;
    mac.verify_slice(&expected).ok()?;
    Uuid::parse_str(id).ok()
}

pub fn read_session(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("hg_session=") {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

pub fn set_header(token: &str) -> String {
    format!("hg_session={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age=2592000")
}

pub fn clear_header() -> String {
    "hg_session=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0".to_string()
}
