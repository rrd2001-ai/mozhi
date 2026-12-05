use crate::extract::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use mozhi_core::{Error, Skill};
use mozhi_gamification::ledger::{self, Award};
use mozhi_gamification::XpReason;
use mozhi_learning::attempts::{self, NewAttempt};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct SubmitAttempt {
    learning_path_id: Uuid,
    exercise_id: Uuid,
    lesson_session_id: Option<Uuid>,
    /// Client-generated; resubmitting the same id is a no-op that returns
    /// the original result (offline sync).
    client_attempt_id: Uuid,
    response: serde_json::Value,
    duration_ms: Option<i32>,
    answered_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct AttemptResult {
    attempt_id: Uuid,
    is_correct: bool,
    score: f32,
    expected: Option<String>,
    xp_awarded: i32,
    replayed: bool,
}

pub async fn submit(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<SubmitAttempt>,
) -> ApiResult<Json<AttemptResult>> {
    if req.response.to_string().len() > 8 * 1024 {
        return Err(Error::Validation("response too large".into()).into());
    }
    let path = mozhi_learning::get_owned(&state.db, auth.id, req.learning_path_id).await?;
    let ex = mozhi_curriculum::lessons::exercise_for_grading(&state.db, req.exercise_id).await?;
    if ex.target_language != path.target_language {
        return Err(Error::NotFound("exercise").into());
    }
    if let Some(sid) = req.lesson_session_id {
        let session = mozhi_learning::sessions::get_owned(&state.db, auth.id, sid).await?;
        if session.learning_path_id != path.id || session.completed_at.is_some() {
            return Err(Error::Validation(
                "lesson_session_id must be an open session of this learning path".into(),
            )
            .into());
        }
    }
    let (kind, skill, content) = (ex.kind, ex.skill, ex.content);

    // Server-side grading is authoritative; the client's own verdict is ignored.
    let grade = mozhi_curriculum::grade(&kind, &content, &req.response).ok_or_else(|| {
        Error::Validation(format!(
            "exercise kind '{kind}' cannot be graded from this response"
        ))
    })?;

    let recorded = attempts::record(
        &state.db,
        NewAttempt {
            learning_path_id: path.id,
            exercise_id: req.exercise_id,
            lesson_session_id: req.lesson_session_id,
            client_attempt_id: req.client_attempt_id,
            response: req.response,
            is_correct: grade.is_correct,
            score: grade.score,
            grader: "deterministic",
            duration_ms: req.duration_ms,
            answered_at: req.answered_at.unwrap_or_else(Utc::now),
        },
    )
    .await?;

    // The ledger is idempotent on the key, so this also runs on replays:
    // if an earlier request recorded the attempt but failed before awarding,
    // the retry completes the award instead of losing it.
    let xp = mozhi_gamification::exercise_xp(recorded.is_correct);
    let newly_awarded = ledger::award(
        &state.db,
        Award {
            user_id: auth.id,
            learning_path_id: Some(path.id),
            amount: xp,
            reason: XpReason::Exercise,
            source_type: "learning_attempt",
            source_id: recorded.id,
            idempotency_key: format!("attempt:{}", recorded.id),
        },
    )
    .await?;
    if !recorded.replayed {
        let skill: Skill = skill.parse()?;
        mozhi_learning::observe_skill(&state.db, path.id, skill, recorded.score, 1.0).await?;
    }

    Ok(Json(AttemptResult {
        attempt_id: recorded.id,
        is_correct: recorded.is_correct,
        score: recorded.score,
        expected: grade.expected,
        xp_awarded: if newly_awarded { xp } else { 0 },
        replayed: recorded.replayed,
    }))
}
