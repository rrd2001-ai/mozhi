//! Accounts, profiles and preferences.

use chrono::{DateTime, Utc};
use mozhi_core::{Error, LanguageCode};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct User {
    pub id: Uuid,
    pub email: String,
    pub display_name: String,
    pub created_at: DateTime<Utc>,
}

#[derive(FromRow)]
struct UserRow {
    id: Uuid,
    email: String,
    display_name: String,
    created_at: DateTime<Utc>,
}

impl From<UserRow> for User {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            display_name: r.display_name,
            created_at: r.created_at,
        }
    }
}

/// Credentials row used only by the login flow.
pub struct Credentials {
    pub user_id: Uuid,
    pub password_hash: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preferences {
    pub interface_language: LanguageCode,
    pub familiar_language: Option<LanguageCode>,
    pub active_learning_path_id: Option<Uuid>,
    pub timezone: String,
    pub show_transliteration: bool,
    pub store_voice_recordings: bool,
    pub allow_training_use: bool,
}

#[derive(FromRow)]
struct PreferencesRow {
    interface_language: String,
    familiar_language: Option<String>,
    active_learning_path_id: Option<Uuid>,
    timezone: String,
    show_transliteration: bool,
    store_voice_recordings: bool,
    allow_training_use: bool,
}

impl TryFrom<PreferencesRow> for Preferences {
    type Error = Error;
    fn try_from(r: PreferencesRow) -> Result<Self, Error> {
        Ok(Self {
            interface_language: r.interface_language.parse()?,
            familiar_language: r.familiar_language.map(|c| c.parse()).transpose()?,
            active_learning_path_id: r.active_learning_path_id,
            timezone: r.timezone,
            show_transliteration: r.show_transliteration,
            store_voice_recordings: r.store_voice_recordings,
            allow_training_use: r.allow_training_use,
        })
    }
}

pub struct NewUser<'a> {
    pub email: &'a str,
    pub password_hash: &'a str,
    pub display_name: &'a str,
    pub familiar_language: Option<LanguageCode>,
    pub interface_language: LanguageCode,
    pub timezone: Option<&'a str>,
}

/// Create a user and their default preferences atomically.
pub async fn create(pool: &PgPool, new: NewUser<'_>) -> Result<User, Error> {
    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let row: UserRow = sqlx::query_as(
        "INSERT INTO users (email, password_hash, display_name)
         VALUES ($1, $2, $3)
         RETURNING id, email::text AS email, display_name, created_at",
    )
    .bind(new.email)
    .bind(new.password_hash)
    .bind(new.display_name)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            Error::Conflict("email already registered")
        }
        _ => Error::internal(e),
    })?;

    sqlx::query(
        "INSERT INTO user_preferences (user_id, interface_language, familiar_language, timezone)
         VALUES ($1, $2, $3, COALESCE($4, 'Asia/Kolkata'))",
    )
    .bind(row.id)
    .bind(new.interface_language.as_str())
    .bind(new.familiar_language.map(|l| l.as_str()))
    .bind(new.timezone)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;

    sqlx::query("INSERT INTO streaks (user_id) VALUES ($1)")
        .bind(row.id)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;

    tx.commit().await.map_err(Error::internal)?;
    Ok(row.into())
}

pub async fn find_credentials(pool: &PgPool, email: &str) -> Result<Option<Credentials>, Error> {
    let row: Option<(Uuid, Option<String>, String)> =
        sqlx::query_as("SELECT id, password_hash, status FROM users WHERE email = $1")
            .bind(email)
            .fetch_optional(pool)
            .await
            .map_err(Error::internal)?;
    Ok(row.map(|(user_id, password_hash, status)| Credentials {
        user_id,
        password_hash,
        status,
    }))
}

pub async fn get(pool: &PgPool, id: Uuid) -> Result<User, Error> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email::text AS email, display_name, created_at
         FROM users WHERE id = $1 AND status = 'active'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .map(User::from)
    .ok_or(Error::NotFound("user"))
}

pub async fn preferences(pool: &PgPool, user_id: Uuid) -> Result<Preferences, Error> {
    sqlx::query_as::<_, PreferencesRow>(
        "SELECT interface_language, familiar_language, active_learning_path_id, timezone,
                show_transliteration, store_voice_recordings, allow_training_use
         FROM user_preferences WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("preferences"))?
    .try_into()
}

/// Mark an account for deletion. A worker job hard-deletes after the grace
/// period (cascades remove all learner data; audit rows keep only the id).
pub async fn request_deletion(pool: &PgPool, user_id: Uuid) -> Result<(), Error> {
    let mut tx = pool.begin().await.map_err(Error::internal)?;
    sqlx::query(
        "UPDATE users SET status = 'pending_deletion', deletion_requested_at = now() WHERE id = $1",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;
    sqlx::query("INSERT INTO data_requests (user_id, kind) VALUES ($1, 'delete_account')")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    tx.commit().await.map_err(Error::internal)
}
