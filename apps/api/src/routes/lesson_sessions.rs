use crate::extract::Json;
use crate::extract::Path;
use axum::extract::State;
use axum::http::StatusCode;
use mozhi_curriculum::course_map::CourseMap;
use mozhi_gamification::activity::{self, Activity, DayStatus};
use mozhi_gamification::ledger::{self, Award};
use mozhi_gamification::XpReason;
use mozhi_learning::sessions::{self, LessonSession};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

/// Course map for a path: lessons in order with lock state.
pub async fn course_map(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(path_id): Path<Uuid>,
) -> ApiResult<Json<CourseMap>> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, path_id).await?;
    let progress = sessions::completed_lessons(&state.db, path.id).await?;
    Ok(Json(
        mozhi_curriculum::course_map::load(
            &state.db,
            path.target_language,
            path.teaching_language,
            &progress,
        )
        .await?,
    ))
}

#[derive(Deserialize)]
pub struct StartRequest {
    learning_path_id: Uuid,
    lesson_id: Uuid,
}

pub async fn start(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<StartRequest>,
) -> ApiResult<(StatusCode, Json<LessonSession>)> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, req.learning_path_id).await?;
    let session = sessions::start(&state.db, path.id, req.lesson_id).await?;
    Ok((StatusCode::CREATED, Json(session)))
}

#[derive(Serialize)]
pub struct CompleteResponse {
    session: LessonSession,
    exercises_total: i64,
    exercises_answered: i64,
    xp_awarded: i32,
    day: Option<DayStatus>,
}

pub async fn complete(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<CompleteResponse>> {
    let session = sessions::get_owned(&state.db, auth.id, id).await?;
    let c = sessions::complete(&state.db, session).await?;
    let score = c.session.score.unwrap_or(0.0);

    let xp = mozhi_gamification::lesson_xp(score);
    let newly = ledger::award(
        &state.db,
        Award {
            user_id: auth.id,
            learning_path_id: Some(c.session.learning_path_id),
            amount: xp,
            reason: XpReason::LessonComplete,
            source_type: "lesson_session",
            source_id: c.session.id,
            idempotency_key: format!("lesson:{}", c.session.id),
        },
    )
    .await?;

    let day = if c.newly_completed {
        let path =
            mozhi_learning::get_owned(&state.db, auth.id, c.session.learning_path_id).await?;
        Some(
            activity::record(
                &state.db,
                auth.id,
                path.daily_goal_minutes,
                Activity {
                    seconds: i32::from(c.estimated_minutes) * 60,
                    lessons_completed: 1,
                    ..Default::default()
                },
            )
            .await?,
        )
    } else {
        None
    };

    Ok(Json(CompleteResponse {
        session: c.session,
        exercises_total: c.exercises_total,
        exercises_answered: c.exercises_answered,
        xp_awarded: if newly { xp } else { 0 },
        day,
    }))
}
