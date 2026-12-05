use crate::extract::Json;
use crate::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use mozhi_learning::{LearningPath, LearningPathUpdate, NewLearningPath};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
) -> ApiResult<Json<Vec<LearningPath>>> {
    Ok(Json(
        mozhi_learning::list_for_user(&state.db, auth.id).await?,
    ))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<NewLearningPath>,
) -> ApiResult<(StatusCode, Json<LearningPath>)> {
    mozhi_languages::ensure_enabled(&state.db, req.direction).await?;
    let path = mozhi_learning::create(&state.db, auth.id, req).await?;
    Ok((StatusCode::CREATED, Json(path)))
}

pub async fn get(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<LearningPath>> {
    Ok(Json(
        mozhi_learning::get_owned(&state.db, auth.id, id).await?,
    ))
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<LearningPathUpdate>,
) -> ApiResult<Json<LearningPath>> {
    Ok(Json(
        mozhi_learning::update(&state.db, auth.id, id, req).await?,
    ))
}

pub async fn activate(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<LearningPath>> {
    Ok(Json(
        mozhi_learning::activate(&state.db, auth.id, id).await?,
    ))
}
