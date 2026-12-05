use std::collections::HashMap;

use crate::extract::Json;
use crate::extract::Query;
use axum::extract::State;
use mozhi_adaptation::recommend::{RecurringError, SkillState};
use mozhi_adaptation::{LearnerSnapshot, Recommendation};
use mozhi_core::{Error, Skill};
use mozhi_gamification::ledger::XpSummary;
use mozhi_learning::{LearningPath, SkillMastery};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ProgressQuery {
    learning_path_id: Uuid,
}

#[derive(Serialize)]
pub struct ProgressResponse {
    learning_path: LearningPath,
    skills: Vec<SkillMastery>,
    due_reviews: i64,
    lessons_completed: i64,
    recommendation: Recommendation,
    xp: XpSummary,
}

pub async fn get(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ProgressQuery>,
) -> ApiResult<Json<ProgressResponse>> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, q.learning_path_id).await?;
    let skills = mozhi_learning::skill_mastery(&state.db, path.id).await?;

    let (due_reviews, lessons_completed): (i64, i64) = sqlx::query_as(
        "SELECT
            (SELECT count(*) FROM spaced_repetition WHERE learning_path_id = $1 AND due_at <= now()),
            (SELECT count(*) FROM lesson_progress WHERE learning_path_id = $1 AND status = 'completed')",
    )
    .bind(path.id)
    .fetch_one(&state.db)
    .await
    .map_err(Error::internal)?;

    let errors: Vec<(String, String, i32)> = sqlx::query_as(
        "SELECT error_code, category, recent_occurrences FROM learner_error_patterns
         WHERE learning_path_id = $1 AND resolved_at IS NULL
         ORDER BY recent_occurrences DESC LIMIT 10",
    )
    .bind(path.id)
    .fetch_all(&state.db)
    .await
    .map_err(Error::internal)?;

    let snapshot = LearnerSnapshot {
        band: path.proficiency_band,
        skills: skills
            .iter()
            .filter_map(|m| {
                let skill: Skill = m.skill.parse().ok()?;
                Some((
                    skill,
                    SkillState {
                        mastery: m.mastery,
                        confidence: m.confidence,
                        evidence: m.evidence_count,
                    },
                ))
            })
            .collect::<HashMap<_, _>>(),
        recurring_errors: errors
            .into_iter()
            .map(
                |(error_code, category, recent_occurrences)| RecurringError {
                    error_code,
                    category,
                    recent_occurrences,
                },
            )
            .collect(),
        due_reviews,
    };

    Ok(Json(ProgressResponse {
        recommendation: mozhi_adaptation::recommend(&snapshot),
        xp: mozhi_gamification::ledger::summary(&state.db, auth.id).await?,
        learning_path: path,
        skills,
        due_reviews,
        lessons_completed,
    }))
}

pub async fn gamification(
    State(state): State<AppState>,
    auth: AuthUser,
) -> ApiResult<Json<XpSummary>> {
    Ok(Json(
        mozhi_gamification::ledger::summary(&state.db, auth.id).await?,
    ))
}
