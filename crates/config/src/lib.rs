//! Runtime configuration, read once at startup from environment variables
//! (optionally via a `.env` file loaded by the binary). Secrets never have
//! defaults: a missing secret is a startup error, not a silent fallback.

use std::env;
use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value for {0}: {1}")]
    Invalid(&'static str, String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    Development,
    Test,
    Production,
}

#[derive(Clone)]
pub struct Config {
    pub environment: Environment,
    pub http_addr: String,
    pub database: DatabaseConfig,
    pub redis_url: Option<String>,
    pub auth: AuthConfig,
    pub cors_origins: Vec<String>,
    pub ai: AiConfig,
}

#[derive(Clone)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub run_migrations: bool,
}

#[derive(Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub jwt_issuer: String,
    pub access_token_ttl: Duration,
    pub refresh_token_ttl: Duration,
}

#[derive(Clone)]
pub struct AiConfig {
    /// `mock` (deterministic, offline), `anthropic`, `openai_compatible`, `ollama`.
    pub provider: String,
    pub model: String,
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub request_timeout: Duration,
}

// Hand-written so secrets never reach logs via `{:?}`.
impl std::fmt::Debug for AuthConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthConfig")
            .field("jwt_secret", &"<redacted>")
            .field("jwt_issuer", &self.jwt_issuer)
            .field("access_token_ttl", &self.access_token_ttl)
            .field("refresh_token_ttl", &self.refresh_token_ttl)
            .finish()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let environment = match opt("MOZHI_ENV").as_deref() {
            None | Some("development") => Environment::Development,
            Some("test") => Environment::Test,
            Some("production") => Environment::Production,
            Some(other) => return Err(ConfigError::Invalid("MOZHI_ENV", other.into())),
        };

        let jwt_secret = req("JWT_SECRET")?;
        if jwt_secret.len() < 32 {
            return Err(ConfigError::Invalid(
                "JWT_SECRET",
                "must be at least 32 bytes".into(),
            ));
        }

        Ok(Self {
            environment,
            http_addr: opt("HTTP_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            database: DatabaseConfig {
                url: req("DATABASE_URL")?,
                max_connections: parse_or("DATABASE_MAX_CONNECTIONS", 20)?,
                run_migrations: parse_or("DATABASE_RUN_MIGRATIONS", true)?,
            },
            redis_url: opt("REDIS_URL"),
            auth: AuthConfig {
                jwt_secret,
                jwt_issuer: opt("JWT_ISSUER").unwrap_or_else(|| "mozhi".into()),
                access_token_ttl: Duration::from_secs(parse_or("ACCESS_TOKEN_TTL_SECS", 900)?),
                refresh_token_ttl: Duration::from_secs(parse_or(
                    "REFRESH_TOKEN_TTL_SECS",
                    60 * 60 * 24 * 30,
                )?),
            },
            cors_origins: opt("CORS_ORIGINS")
                .map(|s| s.split(',').map(|o| o.trim().to_string()).collect())
                .unwrap_or_default(),
            ai: AiConfig {
                provider: opt("AI_PROVIDER").unwrap_or_else(|| "mock".into()),
                model: opt("AI_MODEL").unwrap_or_default(),
                api_key: opt("AI_API_KEY"),
                base_url: opt("AI_BASE_URL"),
                request_timeout: Duration::from_secs(parse_or("AI_TIMEOUT_SECS", 20)?),
            },
        })
    }
}

fn opt(key: &str) -> Option<String> {
    env::var(key).ok().filter(|v| !v.is_empty())
}

fn req(key: &'static str) -> Result<String, ConfigError> {
    opt(key).ok_or(ConfigError::Missing(key))
}

fn parse_or<T: std::str::FromStr>(key: &'static str, default: T) -> Result<T, ConfigError> {
    match opt(key) {
        None => Ok(default),
        Some(v) => v.parse().map_err(|_| ConfigError::Invalid(key, v)),
    }
}
