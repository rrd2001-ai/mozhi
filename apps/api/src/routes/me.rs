use crate::extract::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

#[derive(Serialize)]
pub struct MeResponse {
    user: mozhi_users::User,
    preferences: mozhi_users::Preferences,
    learning_paths: Vec<mozhi_learning::LearningPath>,
}

pub async fn get_me(State(state): State<AppState>, auth: AuthUser) -> ApiResult<Json<MeResponse>> {
    let (user, preferences, learning_paths) = tokio::try_join!(
        mozhi_users::get(&state.db, auth.id),
        mozhi_users::preferences(&state.db, auth.id),
        mozhi_learning::list_for_user(&state.db, auth.id),
    )?;
    Ok(Json(MeResponse {
        user,
        preferences,
        learning_paths,
    }))
}

/// Request account deletion. Sessions are revoked immediately; data is
/// erased by the worker after the grace period.
pub async fn delete_me(State(state): State<AppState>, auth: AuthUser) -> ApiResult<StatusCode> {
    mozhi_users::request_deletion(&state.db, auth.id).await?;
    Ok(StatusCode::ACCEPTED)
}
