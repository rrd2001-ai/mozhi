//! Immutable answer log. Writes are idempotent on `client_attempt_id`, so a
//! mobile client can replay its offline queue safely.

use chrono::{DateTime, Utc};
use mozhi_core::Error;
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

pub struct NewAttempt {
    pub learning_path_id: Uuid,
    pub exercise_id: Uuid,
    pub lesson_session_id: Option<Uuid>,
    pub client_attempt_id: Uuid,
    pub response: serde_json::Value,
    pub is_correct: bool,
    pub score: f32,
    pub grader: &'static str,
    pub duration_ms: Option<i32>,
    pub answered_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecordedAttempt {
    pub id: Uuid,
    pub is_correct: bool,
    pub score: f32,
    /// True when this client_attempt_id had already been recorded; the
    /// original result is returned and no side effects run again.
    pub replayed: bool,
}

pub async fn record(pool: &PgPool, a: NewAttempt) -> Result<RecordedAttempt, Error> {
    // Clamp client clocks: never in the future, never more than 30 days back.
    let now = Utc::now();
    let answered_at = a.answered_at.min(now).max(now - chrono::Duration::days(30));

    let inserted = sqlx::query(
        "INSERT INTO learning_attempts
             (learning_path_id, lesson_session_id, exercise_id, client_attempt_id,
              response, is_correct, score, grader, duration_ms, answered_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (learning_path_id, client_attempt_id) DO NOTHING
         RETURNING id",
    )
    .bind(a.learning_path_id)
    .bind(a.lesson_session_id)
    .bind(a.exercise_id)
    .bind(a.client_attempt_id)
    .bind(&a.response)
    .bind(a.is_correct)
    .bind(a.score)
    .bind(a.grader)
    .bind(a.duration_ms)
    .bind(answered_at)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?;

    if let Some(row) = inserted {
        return Ok(RecordedAttempt {
            id: row.get("id"),
            is_correct: a.is_correct,
            score: a.score,
            replayed: false,
        });
    }

    let row = sqlx::query(
        "SELECT id, is_correct, score FROM learning_attempts
         WHERE learning_path_id = $1 AND client_attempt_id = $2",
    )
    .bind(a.learning_path_id)
    .bind(a.client_attempt_id)
    .fetch_one(pool)
    .await
    .map_err(Error::internal)?;
    Ok(RecordedAttempt {
        id: row.get("id"),
        is_correct: row.get("is_correct"),
        score: row.get("score"),
        replayed: true,
    })
}
