//! Lesson sessions: group attempts and complete lessons.
//!
//! Completion is scored on the server from the attempts in the session (latest
//! attempt per exercise, averaged over all exercises in the lesson, so
//! skipping exercises lowers the score). Completing is idempotent: a second
//! call returns the stored result.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use mozhi_core::Error;
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct LessonSession {
    pub id: Uuid,
    pub learning_path_id: Uuid,
    pub lesson_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub score: Option<f32>,
}

/// Start a session. The lesson must belong to the path's target-language
/// published course. Caller has verified path ownership.
pub async fn start(pool: &PgPool, path_id: Uuid, lesson_id: Uuid) -> Result<LessonSession, Error> {
    let row = sqlx::query(
        "INSERT INTO lesson_sessions (learning_path_id, lesson_id)
         SELECT p.id, l.id
         FROM learning_paths p
         JOIN lessons l ON l.id = $2
         JOIN units u ON u.id = l.unit_id
         JOIN course_levels cl ON cl.id = u.level_id
         JOIN courses c ON c.id = cl.course_id
         WHERE p.id = $1 AND c.target_language = p.target_language AND c.status = 'published'
         RETURNING id, started_at",
    )
    .bind(path_id)
    .bind(lesson_id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("lesson"))?;

    sqlx::query(
        "INSERT INTO lesson_progress (learning_path_id, lesson_id, status)
         VALUES ($1, $2, 'in_progress')
         ON CONFLICT (learning_path_id, lesson_id) DO NOTHING",
    )
    .bind(path_id)
    .bind(lesson_id)
    .execute(pool)
    .await
    .map_err(Error::internal)?;

    Ok(LessonSession {
        id: row.get("id"),
        learning_path_id: path_id,
        lesson_id,
        started_at: row.get("started_at"),
        completed_at: None,
        score: None,
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct Completion {
    pub session: LessonSession,
    pub estimated_minutes: i16,
    pub exercises_total: i64,
    pub exercises_answered: i64,
    /// False when the session had already been completed (no new rewards).
    pub newly_completed: bool,
}

/// Session scoped to the owner through its path.
pub async fn get_owned(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<LessonSession, Error> {
    let row = sqlx::query(
        "SELECT s.id, s.learning_path_id, s.lesson_id, s.started_at, s.completed_at, s.score
         FROM lesson_sessions s JOIN learning_paths p ON p.id = s.learning_path_id
         WHERE s.id = $1 AND p.user_id = $2",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("lesson session"))?;
    Ok(LessonSession {
        id: row.get("id"),
        learning_path_id: row.get("learning_path_id"),
        lesson_id: row.get("lesson_id"),
        started_at: row.get("started_at"),
        completed_at: row.get("completed_at"),
        score: row.get("score"),
    })
}

pub async fn complete(pool: &PgPool, session: LessonSession) -> Result<Completion, Error> {
    let mut tx = pool.begin().await.map_err(Error::internal)?;

    // Lock the session row so concurrent completes serialize.
    let completed_at: Option<DateTime<Utc>> =
        sqlx::query_scalar("SELECT completed_at FROM lesson_sessions WHERE id = $1 FOR UPDATE")
            .bind(session.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(Error::internal)?;

    let (total, answered, score_sum, minutes): (i64, i64, f64, i16) = sqlx::query_as(
        "WITH latest AS (
             SELECT DISTINCT ON (exercise_id) exercise_id, score
             FROM learning_attempts WHERE lesson_session_id = $1
             ORDER BY exercise_id, answered_at DESC
         )
         SELECT (SELECT count(*) FROM exercises WHERE lesson_id = $2),
                (SELECT count(*) FROM latest),
                COALESCE((SELECT sum(score) FROM latest), 0)::float8,
                (SELECT estimated_minutes FROM lessons WHERE id = $2)",
    )
    .bind(session.id)
    .bind(session.lesson_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(Error::internal)?;

    if completed_at.is_some() {
        tx.commit().await.map_err(Error::internal)?;
        return Ok(Completion {
            session,
            estimated_minutes: minutes,
            exercises_total: total,
            exercises_answered: answered,
            newly_completed: false,
        });
    }
    if answered == 0 {
        return Err(Error::Conflict(
            "answer at least one exercise before completing",
        ));
    }
    let score = if total > 0 {
        (score_sum / total as f64) as f32
    } else {
        0.0
    };

    let row = sqlx::query(
        "UPDATE lesson_sessions SET completed_at = now(), score = $2 WHERE id = $1
         RETURNING completed_at",
    )
    .bind(session.id)
    .bind(score)
    .fetch_one(&mut *tx)
    .await
    .map_err(Error::internal)?;

    sqlx::query(
        "INSERT INTO lesson_progress
             (learning_path_id, lesson_id, status, best_score, completions, last_completed_at)
         VALUES ($1, $2, 'completed', $3, 1, now())
         ON CONFLICT (learning_path_id, lesson_id) DO UPDATE SET
             status = 'completed',
             best_score = GREATEST(COALESCE(lesson_progress.best_score, 0), EXCLUDED.best_score),
             completions = lesson_progress.completions + 1,
             last_completed_at = now()",
    )
    .bind(session.learning_path_id)
    .bind(session.lesson_id)
    .bind(score)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;
    tx.commit().await.map_err(Error::internal)?;

    Ok(Completion {
        session: LessonSession {
            completed_at: row.get("completed_at"),
            score: Some(score),
            ..session
        },
        estimated_minutes: minutes,
        exercises_total: total,
        exercises_answered: answered,
        newly_completed: true,
    })
}

/// Completed lessons of a path with best scores (for the course map).
pub async fn completed_lessons(
    pool: &PgPool,
    path_id: Uuid,
) -> Result<HashMap<Uuid, Option<f32>>, Error> {
    let rows: Vec<(Uuid, Option<f32>)> = sqlx::query_as(
        "SELECT lesson_id, best_score FROM lesson_progress
         WHERE learning_path_id = $1 AND status = 'completed'",
    )
    .bind(path_id)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    Ok(rows.into_iter().collect())
}
