use crate::extract::Json;
use crate::extract::{Path, Query};
use axum::extract::State;
use mozhi_core::Error;
use mozhi_curriculum::lessons::LessonView;
use serde::Deserialize;
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct LessonQuery {
    learning_path_id: Uuid,
}

/// A lesson rendered for one of the caller's learning paths: instructional
/// text in the path's teaching language, translations from its source language.
pub async fn get(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<LessonQuery>,
) -> ApiResult<Json<LessonView>> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, q.learning_path_id).await?;
    let lesson = mozhi_curriculum::lessons::load_for_direction(
        &state.db,
        id,
        path.source_language,
        path.teaching_language,
    )
    .await?;
    let target_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM lessons l JOIN units u ON u.id = l.unit_id
                        JOIN course_levels cl ON cl.id = u.level_id
                        JOIN courses c ON c.id = cl.course_id
                        WHERE l.id = $1 AND c.target_language = $2)",
    )
    .bind(id)
    .bind(path.target_language.as_str())
    .fetch_one(&state.db)
    .await
    .map_err(Error::internal)?;
    if !target_ok {
        return Err(Error::NotFound("lesson").into());
    }
    Ok(Json(lesson))
}
