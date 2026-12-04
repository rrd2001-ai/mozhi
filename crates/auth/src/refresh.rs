//! Rotating refresh tokens backed by the `refresh_tokens` table.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use mozhi_core::Error;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub struct IssuedRefreshToken {
    /// The opaque token, returned to the client once and never stored.
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

fn generate() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    (token, hash)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Start a new token family (on login or registration).
pub async fn issue(
    pool: &PgPool,
    user_id: Uuid,
    ttl: std::time::Duration,
    device_label: Option<&str>,
) -> Result<IssuedRefreshToken, Error> {
    insert(pool, user_id, Uuid::new_v4(), ttl, device_label).await
}

async fn insert<'e, E>(
    exec: E,
    user_id: Uuid,
    family_id: Uuid,
    ttl: std::time::Duration,
    device_label: Option<&str>,
) -> Result<IssuedRefreshToken, Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let (token, hash) = generate();
    let expires_at = Utc::now() + ChronoDuration::seconds(ttl.as_secs() as i64);
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, family_id, token_hash, device_label, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(family_id)
    .bind(&hash)
    .bind(device_label)
    .bind(expires_at)
    .execute(exec)
    .await
    .map_err(Error::internal)?;
    Ok(IssuedRefreshToken { token, expires_at })
}

/// Exchange a refresh token for a new one. Returns the user id and new token.
///
/// If the presented token was already rotated or revoked, the entire family is
/// revoked: someone else may hold a copy.
pub async fn rotate(
    pool: &PgPool,
    presented: &str,
    ttl: std::time::Duration,
) -> Result<(Uuid, IssuedRefreshToken), Error> {
    let hash = hash_token(presented);
    let mut tx = pool.begin().await.map_err(Error::internal)?;

    let row = sqlx::query(
        "SELECT id, user_id, family_id, expires_at, revoked_at, device_label
         FROM refresh_tokens WHERE token_hash = $1 FOR UPDATE",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::Unauthorized)?;

    let id: Uuid = row.get("id");
    let user_id: Uuid = row.get("user_id");
    let family_id: Uuid = row.get("family_id");
    let expires_at: DateTime<Utc> = row.get("expires_at");
    let revoked_at: Option<DateTime<Utc>> = row.get("revoked_at");
    let device_label: Option<String> = row.get("device_label");

    if revoked_at.is_some() {
        sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE family_id = $1 AND revoked_at IS NULL")
            .bind(family_id)
            .execute(&mut *tx)
            .await
            .map_err(Error::internal)?;
        sqlx::query("INSERT INTO audit_log (actor_user_id, action, target_type, target_id) VALUES ($1, 'auth.refresh_token_reuse', 'token_family', $2)")
            .bind(user_id)
            .bind(family_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(Error::internal)?;
        tx.commit().await.map_err(Error::internal)?;
        tracing::warn!(%user_id, %family_id, "refresh token reuse detected; family revoked");
        return Err(Error::Unauthorized);
    }
    if expires_at <= Utc::now() {
        return Err(Error::Unauthorized);
    }

    let issued = insert(&mut *tx, user_id, family_id, ttl, device_label.as_deref()).await?;
    sqlx::query(
        "UPDATE refresh_tokens
         SET revoked_at = now(),
             replaced_by = (SELECT id FROM refresh_tokens WHERE token_hash = $2)
         WHERE id = $1",
    )
    .bind(id)
    .bind(hash_token(&issued.token))
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;
    tx.commit().await.map_err(Error::internal)?;
    Ok((user_id, issued))
}

/// Revoke the family of the presented token (logout on one device).
pub async fn revoke_family(pool: &PgPool, presented: &str) -> Result<(), Error> {
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = now()
         WHERE revoked_at IS NULL
           AND family_id = (SELECT family_id FROM refresh_tokens WHERE token_hash = $1)",
    )
    .bind(hash_token(presented))
    .execute(pool)
    .await
    .map_err(Error::internal)?;
    Ok(())
}
