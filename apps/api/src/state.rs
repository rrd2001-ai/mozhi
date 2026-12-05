use axum::extract::FromRef;
use mozhi_auth::TokenIssuer;
use sqlx::PgPool;

use crate::rate_limit::RateLimiter;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub tokens: TokenIssuer,
    pub limiter: RateLimiter,
}

impl FromRef<AppState> for RateLimiter {
    fn from_ref(s: &AppState) -> Self {
        s.limiter.clone()
    }
}
