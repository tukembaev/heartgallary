use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::error::ApiError;

/// Fixed-window counter. Auth and mutations share one process-local map.
#[derive(Debug)]
pub struct Limiter {
    inner: Mutex<HashMap<String, Vec<Instant>>>,
}

impl Limiter {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn hit(&self, key: &str, limit: usize, window: Duration) -> Result<(), ApiError> {
        let mut guard = self.inner.lock().unwrap_or_else(|poison| poison.into_inner());
        let now = Instant::now();
        let hits = guard.entry(key.to_string()).or_default();
        hits.retain(|at| now.duration_since(*at) < window);
        if hits.len() >= limit {
            return Err(ApiError::TooMany);
        }
        hits.push(now);
        if guard.len() > 10_000 {
            guard.retain(|_, times| times.iter().any(|at| now.duration_since(*at) < window));
        }
        Ok(())
    }
}
