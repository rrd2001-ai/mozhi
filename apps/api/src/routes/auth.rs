use crate::extract::Json;
use axum::extract::State;
use axum::http::StatusCode;
use mozhi_auth::{password, refresh};
use mozhi_core::{Error, LanguageCode};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::error::{validate, ApiError, ApiResult};

static DUMMY_HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    password::hash_password("dummy-password-for-timing").expect("argon2 hashing works")
});
use crate::state::AppState;

#[derive(Deserialize, Validate)]
pub struct RegisterRequest {
    #[validate(email, length(max = 254))]
    email: String,
    password: String,
    #[validate(length(min = 1, max = 80))]
    display_name: String,
    familiar_language: Option<LanguageCode>,
    interface_language: Option<LanguageCode>,
    #[validate(length(max = 64))]
    timezone: Option<String>,
    #[validate(length(max = 80))]
    device_label: Option<String>,
}

#[derive(Deserialize, Validate)]
pub struct LoginRequest {
    #[validate(email)]
    email: String,
    #[validate(length(min = 1, max = 128))]
    password: String,
    #[validate(length(max = 80))]
    device_label: Option<String>,
}

#[derive(Deserialize)]
pub struct RefreshRequest {
    refresh_token: String,
}

#[derive(Serialize)]
pub struct TokenPair {
    access_token: String,
    token_type: &'static str,
    expires_in: u64,
    refresh_token: String,
    refresh_expires_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize)]
pub struct AuthResponse {
    user: mozhi_users::User,
    tokens: TokenPair,
}

async fn hash_blocking(pw: String) -> Result<String, Error> {
    tokio::task::spawn_blocking(move || password::hash_password(&pw))
        .await
        .map_err(Error::internal)?
}

async fn tokens_for(
    state: &AppState,
    user_id: uuid::Uuid,
    device: Option<&str>,
) -> Result<TokenPair, Error> {
    let access = state.tokens.issue_access(user_id)?;
    let r = refresh::issue(&state.db, user_id, state.tokens.refresh_ttl, device).await?;
    Ok(TokenPair {
        access_token: access,
        token_type: "Bearer",
        expires_in: state.tokens.access_ttl.as_secs(),
        refresh_token: r.token,
        refresh_expires_at: r.expires_at,
    })
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<(StatusCode, Json<AuthResponse>)> {
    validate(&req)?;
    password::validate_password_policy(&req.password)?;
    if let Some(tz) = &req.timezone {
        if tz.parse::<chrono_tz::Tz>().is_err() {
            return Err(Error::Validation(
                "timezone must be an IANA name, e.g. Asia/Kolkata".into(),
            )
            .into());
        }
    }
    let hash = hash_blocking(req.password).await?;
    let email = req.email.trim().to_lowercase();
    let user = mozhi_users::create(
        &state.db,
        mozhi_users::NewUser {
            email: &email,
            password_hash: &hash,
            display_name: req.display_name.trim(),
            familiar_language: req.familiar_language,
            interface_language: req
                .interface_language
                .or(req.familiar_language)
                .unwrap_or(LanguageCode::En),
            timezone: req.timezone.as_deref(),
        },
    )
    .await?;
    let tokens = tokens_for(&state, user.id, req.device_label.as_deref()).await?;
    Ok((StatusCode::CREATED, Json(AuthResponse { user, tokens })))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> ApiResult<Json<AuthResponse>> {
    validate(&req)?;
    let email = req.email.trim().to_lowercase();
    let creds = mozhi_users::find_credentials(&state.db, &email).await?;

    // Verify against a dummy hash when the user does not exist, so response
    // timing does not reveal which emails are registered.
    let dummy = || DUMMY_HASH.clone();
    let (hash, user_id, active) = match &creds {
        Some(c) => (
            c.password_hash.clone().unwrap_or_else(dummy),
            Some(c.user_id),
            c.status == "active",
        ),
        None => (dummy(), None, false),
    };
    let pw = req.password.clone();
    let ok = tokio::task::spawn_blocking(move || password::verify_password(&pw, &hash))
        .await
        .map_err(Error::internal)?;

    let user_id = match (ok, user_id, active) {
        (true, Some(id), true) => id,
        _ => return Err(ApiError(Error::Unauthorized)),
    };
    let user = mozhi_users::get(&state.db, user_id).await?;
    let tokens = tokens_for(&state, user.id, req.device_label.as_deref()).await?;
    Ok(Json(AuthResponse { user, tokens }))
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> ApiResult<Json<TokenPair>> {
    let (user_id, r) =
        refresh::rotate(&state.db, &req.refresh_token, state.tokens.refresh_ttl).await?;
    // Reject refresh for accounts that are no longer active.
    mozhi_users::get(&state.db, user_id)
        .await
        .map_err(|_| ApiError(Error::Unauthorized))?;
    Ok(Json(TokenPair {
        access_token: state.tokens.issue_access(user_id)?,
        token_type: "Bearer",
        expires_in: state.tokens.access_ttl.as_secs(),
        refresh_token: r.token,
        refresh_expires_at: r.expires_at,
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> ApiResult<StatusCode> {
    refresh::revoke_family(&state.db, &req.refresh_token).await?;
    Ok(StatusCode::NO_CONTENT)
}
