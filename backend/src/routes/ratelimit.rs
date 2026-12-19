//! Small in-memory fixed-window rate limiter (W4-07).
//!
//! It guards the endpoints that are expensive or mutate demo state:
//! `analyze`, `prices/refresh` and `demo/*`. State is per process, which is
//! sufficient for a single-instance demo deployment.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::error::AppError;

#[derive(Debug)]
pub struct RateLimiter {
    window: Duration,
    hits: Mutex<HashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    pub fn new(window: Duration) -> Self {
        Self {
            window,
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// Returns true when the request is within `limit` for this key's window.
    pub fn allow_at(&self, key: &str, limit: u32, now: Instant) -> bool {
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if hits.len() > 10_000 {
            let window = self.window;
            hits.retain(|_, (start, _)| now.duration_since(*start) < window);
        }
        let entry = hits.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        if entry.1 >= limit {
            return false;
        }
        entry.1 += 1;
        true
    }
}

/// Requests per minute for a path, or `None` when it is not limited.
pub fn limit_for(path: &str) -> Option<u32> {
    if path.starts_with("/api/demo/") {
        Some(30)
    } else if path == "/api/allocations/analyze" || path == "/api/allocations" {
        Some(20)
    } else if path == "/api/prices/refresh" {
        Some(6)
    } else {
        None
    }
}

pub async fn enforce(
    State(limiter): State<Arc<RateLimiter>>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let path = request.uri().path().to_string();
    // Only mutating calls are limited; reads of /api/allocations stay free.
    if request.method() != axum::http::Method::POST {
        return Ok(next.run(request).await);
    }
    let Some(limit) = limit_for(&path) else {
        return Ok(next.run(request).await);
    };
    let ip = request
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .or_else(|| {
            request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|c| c.0.ip().to_string())
        })
        .unwrap_or_else(|| "local".into());
    let bucket = if path.starts_with("/api/demo/") {
        "demo"
    } else {
        path.as_str()
    };
    if !limiter.allow_at(&format!("{ip}|{bucket}"), limit, Instant::now()) {
        return Err(AppError::TooManyRequests(format!(
            "batas {limit} permintaan/menit untuk {bucket}; coba lagi sebentar"
        )));
    }
    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_limit_and_resets_next_window() {
        let rl = RateLimiter::new(Duration::from_secs(60));
        let t0 = Instant::now();
        assert!(rl.allow_at("a", 2, t0));
        assert!(rl.allow_at("a", 2, t0));
        assert!(!rl.allow_at("a", 2, t0));
        assert!(rl.allow_at("b", 2, t0), "other keys are independent");
        assert!(rl.allow_at("a", 2, t0 + Duration::from_secs(61)));
    }

    #[test]
    fn only_expensive_paths_are_limited() {
        assert_eq!(limit_for("/api/demo/reset"), Some(30));
        assert_eq!(limit_for("/api/allocations/analyze"), Some(20));
        assert_eq!(limit_for("/api/prices/refresh"), Some(6));
        assert_eq!(limit_for("/api/prices"), None);
        assert_eq!(limit_for("/healthz"), None);
    }
}
