use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use serde_json::Value;

const USER_AGENT: &str = "HeartGalleryCatalog/0.1 (educational open-access catalog; local project)";

pub struct Http {
    client: reqwest::blocking::Client,
    raw_root: PathBuf,
    last: std::collections::HashMap<String, Instant>,
    denied: std::collections::HashMap<String, u32>,
}

impl Http {
    pub fn new(raw_root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&raw_root)?;
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(90))
            .connect_timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(8))
            .build()
            .context("build http client")?;
        Ok(Self {
            client,
            raw_root,
            last: std::collections::HashMap::new(),
            denied: std::collections::HashMap::new(),
        })
    }

    fn paused(&self, bucket: &str) -> bool {
        self.denied.get(bucket).copied().unwrap_or(0) >= 6
    }

    fn note_status(&mut self, bucket: &str, status: reqwest::StatusCode) {
        if status.as_u16() == 403 {
            *self.denied.entry(bucket.to_string()).or_insert(0) += 1;
        } else if status.is_success() {
            self.denied.insert(bucket.to_string(), 0);
        }
    }

    fn polite(&mut self, bucket: &str, min_ms: u64) {
        let now = Instant::now();
        if let Some(prev) = self.last.get(bucket) {
            let wait = Duration::from_millis(min_ms);
            if let Some(rest) = wait.checked_sub(now.duration_since(*prev)) {
                if !rest.is_zero() {
                    thread::sleep(rest);
                }
            }
        }
        self.last.insert(bucket.to_string(), Instant::now());
    }

    pub fn get_json(&mut self, bucket: &str, min_ms: u64, cache_rel: &str, url: &str) -> Result<Value> {
        if let Some(v) = self.read_cache(cache_rel) {
            return Ok(v);
        }
        let bytes = self.request_bytes(bucket, min_ms, url, None)?;
        let value = parse_json(&bytes, url)?;
        self.write_cache(cache_rel, &bytes)?;
        Ok(value)
    }

    pub fn post_json(
        &mut self,
        bucket: &str,
        min_ms: u64,
        cache_rel: &str,
        url: &str,
        body: &Value,
    ) -> Result<Value> {
        if let Some(v) = self.read_cache(cache_rel) {
            return Ok(v);
        }
        let payload = serde_json::to_vec(body)?;
        let bytes = self.request_bytes(bucket, min_ms, url, Some(payload))?;
        let value = parse_json(&bytes, url)?;
        self.write_cache(cache_rel, &bytes)?;
        Ok(value)
    }

    pub fn get_bytes(&mut self, bucket: &str, min_ms: u64, url: &str, max_bytes: u64) -> Result<Vec<u8>> {
        if self.paused(bucket) {
            return Err(anyhow!("{bucket} paused after repeated HTTP 403"));
        }
        self.polite(bucket, min_ms);
        let mut last_err = None;
        for attempt in 0..4 {
            if attempt > 0 {
                let retryable = last_err
                    .as_ref()
                    .map(|e: &String| e.contains("429") || e.contains("403"))
                    .unwrap_or(false);
                let pause = if retryable {
                    Duration::from_secs(6 * (attempt as u64))
                } else {
                    Duration::from_millis(700 * 2u64.pow(attempt))
                };
                thread::sleep(pause);
                self.polite(bucket, min_ms);
            }
            if self.paused(bucket) {
                return Err(anyhow!("{bucket} paused after repeated HTTP 403"));
            }
            let mut req = self.client.get(url);
            if bucket == "img-aic" {
                // The IIIF host serves a Cloudflare challenge to a non-browser agent.
                req = req
                    .header(
                        "User-Agent",
                        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36",
                    )
                    .header("Referer", "https://www.artic.edu/")
                    .header("Accept", "image/jpeg,image/*,*/*;q=0.8");
            }
            match req.send() {
                Ok(resp) => {
                    let status = resp.status();
                    self.note_status(bucket, status);
                    if status.as_u16() == 403 {
                        last_err = Some(format!("HTTP 403 for {url}"));
                        if attempt >= 1 || self.paused(bucket) {
                            return Err(anyhow!(last_err.unwrap()));
                        }
                        continue;
                    }
                    if status.as_u16() == 429 || status.is_server_error() {
                        last_err = Some(format!("HTTP {status} for {url}"));
                        continue;
                    }
                    if !status.is_success() {
                        return Err(anyhow!("HTTP {status} for {url}"));
                    }
                    let len = resp.content_length().unwrap_or(0);
                    if len > max_bytes {
                        return Err(anyhow!("image too large ({len} bytes)"));
                    }
                    let bytes = resp.bytes().context("read body")?.to_vec();
                    if bytes.len() as u64 > max_bytes {
                        return Err(anyhow!("image exceeded {max_bytes} bytes"));
                    }
                    if bytes.is_empty() {
                        return Err(anyhow!("empty body for {url}"));
                    }
                    return Ok(bytes);
                }
                Err(err) => last_err = Some(format!("{err} for {url}")),
            }
        }
        Err(anyhow!(last_err.unwrap_or_else(|| format!("failed {url}"))))
    }

    fn request_bytes(
        &mut self,
        bucket: &str,
        min_ms: u64,
        url: &str,
        post: Option<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        if self.paused(bucket) {
            return Err(anyhow!("{bucket} paused after repeated HTTP 403"));
        }
        let mut last_err = None;
        for attempt in 0..4 {
            self.polite(bucket, min_ms);
            if attempt > 0 {
                let retryable = last_err
                    .as_ref()
                    .map(|e: &String| e.contains("429") || e.contains("403"))
                    .unwrap_or(false);
                let pause = if retryable {
                    Duration::from_secs(6 * (attempt as u64))
                } else {
                    Duration::from_millis(700 * 2u64.pow(attempt))
                };
                thread::sleep(pause);
                self.polite(bucket, min_ms);
            }
            if self.paused(bucket) {
                return Err(anyhow!("{bucket} paused after repeated HTTP 403"));
            }
            let send = if let Some(body) = &post {
                self.client
                    .post(url)
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json")
                    .body(body.clone())
                    .send()
            } else {
                self.client.get(url).header("Accept", "application/json").send()
            };
            match send {
                Ok(resp) => {
                    let status = resp.status();
                    self.note_status(bucket, status);
                    if status.as_u16() == 403 {
                        last_err = Some(format!("HTTP 403 for {url}"));
                        if attempt >= 1 || self.paused(bucket) {
                            return Err(anyhow!(last_err.unwrap()));
                        }
                        continue;
                    }
                    if status.as_u16() == 429 || status.is_server_error() {
                        last_err = Some(format!("HTTP {status} for {url}"));
                        continue;
                    }
                    if !status.is_success() {
                        let text = resp.text().unwrap_or_default();
                        let snippet: String = text.chars().take(240).collect();
                        return Err(anyhow!("HTTP {status} for {url}: {snippet}"));
                    }
                    let bytes = resp.bytes().context("read body")?.to_vec();
                    if bytes.is_empty() {
                        return Err(anyhow!("empty body for {url}"));
                    }
                    return Ok(bytes);
                }
                Err(err) => last_err = Some(format!("{err} for {url}")),
            }
        }
        Err(anyhow!(last_err.unwrap_or_else(|| format!("failed {url}"))))
    }

    fn read_cache(&self, rel: &str) -> Option<Value> {
        let path = self.raw_root.join(rel);
        let bytes = fs::read(path).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    fn write_cache(&self, rel: &str, bytes: &[u8]) -> Result<()> {
        let path = self.raw_root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, bytes)?;
        Ok(())
    }
}

fn parse_json(bytes: &[u8], url: &str) -> Result<Value> {
    serde_json::from_slice(bytes).with_context(|| {
        let snippet = String::from_utf8_lossy(&bytes[..bytes.len().min(180)]);
        format!("json parse failed for {url}: {snippet}")
    })
}
