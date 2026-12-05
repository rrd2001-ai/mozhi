//! In-memory fixed-window rate limiting, per client IP and route bucket.
//!
//! Good enough for a single API instance. With several instances, swap the
//! `Mutex<HashMap>` for Redis `INCR` + `EXPIRE` behind the same middleware.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use mozhi_core::Error;

use crate::error::ApiError;

/// (bucket, client) → (window start, count).
type Windows = HashMap<(&'static str, String), (Instant, u32)>;

#[derive(Clone)]
pub struct RateLimiter {
    inner: Arc<Mutex<Windows>>,
    pub trust_proxy: bool,
}

/// A named limit: at most `max` requests per `window` per client.
#[derive(Clone, Copy)]
pub struct Limit {
    pub bucket: &'static str,
    pub max: u32,
    pub window: Duration,
}

pub const AUTH: Limit = Limit {
    bucket: "auth",
    max: 10,
    window: Duration::from_secs(60),
};
pub const WRITES: Limit = Limit {
    bucket: "writes",
    max: 120,
    window: Duration::from_secs(60),
};

impl RateLimiter {
    pub fn new(trust_proxy: bool) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            trust_proxy,
        }
    }

    /// Returns true if the request is allowed.
    pub fn check(&self, limit: Limit, client: &str) -> bool {
        let now = Instant::now();
        let mut map = self.inner.lock().expect("rate limiter mutex poisoned");
        // Opportunistic cleanup keeps memory bounded.
        if map.len() > 50_000 {
            map.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
        }
        let entry = map
            .entry((limit.bucket, client.to_string()))
            .or_insert((now, 0));
        if now.duration_since(entry.0) >= limit.window {
            *entry = (now, 0);
        }
        entry.1 += 1;
        entry.1 <= limit.max
    }

    fn client_key(&self, headers: &HeaderMap, peer: Option<SocketAddr>) -> String {
        if self.trust_proxy {
            if let Some(ip) = headers
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(',').next())
                .and_then(|v| v.trim().parse::<IpAddr>().ok())
            {
                return ip.to_string();
            }
        }
        peer.map(|p| p.ip().to_string())
            .unwrap_or_else(|| "unknown".into())
    }
}

async fn enforce(limiter: RateLimiter, limit: Limit, req: Request, next: Next) -> Response {
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let key = limiter.client_key(req.headers(), peer);
    if !limiter.check(limit, &key) {
        return ApiError(Error::LimitExceeded("too many requests; try again shortly"))
            .into_response();
    }
    next.run(req).await
}

pub async fn auth_limit(State(l): State<RateLimiter>, req: Request, next: Next) -> Response {
    enforce(l, AUTH, req, next).await
}

pub async fn write_limit(State(l): State<RateLimiter>, req: Request, next: Next) -> Response {
    if req.method() == axum::http::Method::GET {
        return next.run(req).await;
    }
    enforce(l, WRITES, req, next).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_allows_up_to_max_per_client() {
        let rl = RateLimiter::new(false);
        let limit = Limit {
            bucket: "t",
            max: 3,
            window: Duration::from_secs(60),
        };
        assert!((0..3).all(|_| rl.check(limit, "1.1.1.1")));
        assert!(!rl.check(limit, "1.1.1.1"));
        assert!(rl.check(limit, "2.2.2.2"));
    }

    #[test]
    fn forwarded_for_only_when_trusted() {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", "9.9.9.9, 10.0.0.1".parse().unwrap());
        let peer: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        assert_eq!(
            RateLimiter::new(false).client_key(&h, Some(peer)),
            "127.0.0.1"
        );
        assert_eq!(RateLimiter::new(true).client_key(&h, Some(peer)), "9.9.9.9");
    }
}
