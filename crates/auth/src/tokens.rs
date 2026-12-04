use std::time::Duration;

use chrono::Utc;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use mozhi_config::AuthConfig;
use mozhi_core::Error;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessClaims {
    /// User id.
    pub sub: Uuid,
    pub iss: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Clone)]
pub struct TokenIssuer {
    encoding: EncodingKey,
    decoding: DecodingKey,
    issuer: String,
    pub access_ttl: Duration,
    pub refresh_ttl: Duration,
}

impl TokenIssuer {
    pub fn new(cfg: &AuthConfig) -> Self {
        Self {
            encoding: EncodingKey::from_secret(cfg.jwt_secret.as_bytes()),
            decoding: DecodingKey::from_secret(cfg.jwt_secret.as_bytes()),
            issuer: cfg.jwt_issuer.clone(),
            access_ttl: cfg.access_token_ttl,
            refresh_ttl: cfg.refresh_token_ttl,
        }
    }

    pub fn issue_access(&self, user_id: Uuid) -> Result<String, Error> {
        let now = Utc::now().timestamp();
        let claims = AccessClaims {
            sub: user_id,
            iss: self.issuer.clone(),
            iat: now,
            exp: now + self.access_ttl.as_secs() as i64,
        };
        encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
            .map_err(|e| Error::Internal(e.into()))
    }

    pub fn verify_access(&self, token: &str) -> Result<AccessClaims, Error> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&self.issuer]);
        validation.leeway = 30;
        decode::<AccessClaims>(token, &self.decoding, &validation)
            .map(|data| data.claims)
            .map_err(|_| Error::Unauthorized)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issuer(secret: &str) -> TokenIssuer {
        TokenIssuer::new(&AuthConfig {
            jwt_secret: secret.into(),
            jwt_issuer: "mozhi-test".into(),
            access_token_ttl: Duration::from_secs(60),
            refresh_token_ttl: Duration::from_secs(3600),
        })
    }

    #[test]
    fn round_trip() {
        let t = issuer("a-very-long-test-secret-of-32-bytes!!");
        let id = Uuid::new_v4();
        let token = t.issue_access(id).unwrap();
        assert_eq!(t.verify_access(&token).unwrap().sub, id);
    }

    #[test]
    fn rejects_foreign_signature() {
        let a = issuer("a-very-long-test-secret-of-32-bytes!!");
        let b = issuer("another-very-long-secret-of-32-bytes!");
        let token = a.issue_access(Uuid::new_v4()).unwrap();
        assert!(b.verify_access(&token).is_err());
    }
}
