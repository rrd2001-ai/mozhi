//! Learning paths: one per user per direction. Every progress record in the
//! system is keyed by `learning_path_id`, so directions never share progress.

pub mod attempts;
pub mod sessions;

use chrono::{DateTime, Utc};
use mozhi_core::{Band, Direction, Error, LanguageCode};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct LearningPath {
    pub id: Uuid,
    pub user_id: Uuid,
    pub source_language: LanguageCode,
    pub target_language: LanguageCode,
    pub teaching_language: LanguageCode,
    pub proficiency_band: Band,
    pub learning_mode: String,
    pub daily_goal_minutes: i16,
    pub goals: Vec<String>,
    pub placement_status: String,
    pub status: String,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl LearningPath {
    pub fn direction(&self) -> Direction {
        // Invariant upheld by the DB check constraint and the constructor.
        Direction::new(self.source_language, self.target_language)
            .expect("stored learning path has source == target")
    }
}

#[derive(FromRow)]
struct PathRow {
    id: Uuid,
    user_id: Uuid,
    source_language: String,
    target_language: String,
    teaching_language: String,
    proficiency_band: String,
    learning_mode: String,
    daily_goal_minutes: i16,
    goals: Vec<String>,
    placement_status: String,
    status: String,
    is_active: bool,
    created_at: DateTime<Utc>,
}

impl TryFrom<PathRow> for LearningPath {
    type Error = Error;
    fn try_from(r: PathRow) -> Result<Self, Error> {
        Ok(Self {
            id: r.id,
            user_id: r.user_id,
            source_language: r.source_language.parse()?,
            target_language: r.target_language.parse()?,
            teaching_language: r.teaching_language.parse()?,
            proficiency_band: r.proficiency_band.parse()?,
            learning_mode: r.learning_mode,
            daily_goal_minutes: r.daily_goal_minutes,
            goals: r.goals,
            placement_status: r.placement_status,
            status: r.status,
            is_active: r.is_active,
            created_at: r.created_at,
        })
    }
}

const SELECT_PATH: &str = "
    SELECT p.id, p.user_id, p.source_language, p.target_language, p.teaching_language,
           p.proficiency_band, p.learning_mode, p.daily_goal_minutes, p.goals,
           p.placement_status, p.status, p.created_at,
           (up.active_learning_path_id = p.id) IS TRUE AS is_active
    FROM learning_paths p
    LEFT JOIN user_preferences up ON up.user_id = p.user_id";

#[derive(Debug, Clone, Deserialize)]
pub struct NewLearningPath {
    pub direction: Direction,
    /// Defaults to the source language.
    pub teaching_language: Option<LanguageCode>,
    pub daily_goal_minutes: Option<i16>,
    #[serde(default)]
    pub goals: Vec<String>,
}

/// Create a path for a direction and make it the user's active path.
/// Seeds one `skill_mastery` row per skill so the learner model is total.
pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    new: NewLearningPath,
) -> Result<LearningPath, Error> {
    let teaching = new.teaching_language.unwrap_or(new.direction.source());
    let goal = new.daily_goal_minutes.unwrap_or(10);
    if !(5..=120).contains(&goal) {
        return Err(Error::Validation(
            "daily_goal_minutes must be between 5 and 120".into(),
        ));
    }
    if new.goals.len() > 8 || new.goals.iter().any(|g| g.is_empty() || g.len() > 40) {
        return Err(Error::Validation(
            "goals: at most 8 entries of 1-40 characters".into(),
        ));
    }

    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO learning_paths
             (user_id, source_language, target_language, teaching_language, daily_goal_minutes, goals)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id",
    )
    .bind(user_id)
    .bind(new.direction.source().as_str())
    .bind(new.direction.target().as_str())
    .bind(teaching.as_str())
    .bind(goal)
    .bind(&new.goals)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            Error::Conflict("a learning path for this direction already exists")
        }
        _ => Error::internal(e),
    })?;

    sqlx::query("INSERT INTO skill_mastery (learning_path_id, skill) SELECT $1, code FROM skills")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;

    // Attach the published course for the target language, if one exists.
    sqlx::query(
        "UPDATE learning_paths SET current_course_id = (
             SELECT id FROM courses WHERE target_language = $2 AND status = 'published'
             ORDER BY published_at DESC LIMIT 1)
         WHERE id = $1",
    )
    .bind(id)
    .bind(new.direction.target().as_str())
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;

    sqlx::query("UPDATE user_preferences SET active_learning_path_id = $2 WHERE user_id = $1")
        .bind(user_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;

    tx.commit().await.map_err(Error::internal)?;
    get_owned(pool, user_id, id).await
}

pub async fn list_for_user(pool: &PgPool, user_id: Uuid) -> Result<Vec<LearningPath>, Error> {
    let rows: Vec<PathRow> = sqlx::query_as(&format!(
        "{SELECT_PATH} WHERE p.user_id = $1 AND p.status <> 'archived' ORDER BY p.created_at"
    ))
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    rows.into_iter().map(LearningPath::try_from).collect()
}

/// Fetch a path, enforcing ownership. A path owned by someone else is
/// reported as not found so ids cannot be probed.
pub async fn get_owned(pool: &PgPool, user_id: Uuid, path_id: Uuid) -> Result<LearningPath, Error> {
    let row: Option<PathRow> =
        sqlx::query_as(&format!("{SELECT_PATH} WHERE p.id = $1 AND p.user_id = $2"))
            .bind(path_id)
            .bind(user_id)
            .fetch_optional(pool)
            .await
            .map_err(Error::internal)?;
    row.ok_or(Error::NotFound("learning path"))?.try_into()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LearningPathUpdate {
    pub teaching_language: Option<LanguageCode>,
    pub daily_goal_minutes: Option<i16>,
    pub status: Option<String>,
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    path_id: Uuid,
    upd: LearningPathUpdate,
) -> Result<LearningPath, Error> {
    if let Some(g) = upd.daily_goal_minutes {
        if !(5..=120).contains(&g) {
            return Err(Error::Validation(
                "daily_goal_minutes must be between 5 and 120".into(),
            ));
        }
    }
    if let Some(s) = &upd.status {
        if !["active", "paused", "archived"].contains(&s.as_str()) {
            return Err(Error::Validation(
                "status must be active, paused or archived".into(),
            ));
        }
    }
    let affected = sqlx::query(
        "UPDATE learning_paths SET
             teaching_language  = COALESCE($3, teaching_language),
             daily_goal_minutes = COALESCE($4, daily_goal_minutes),
             status             = COALESCE($5, status)
         WHERE id = $1 AND user_id = $2",
    )
    .bind(path_id)
    .bind(user_id)
    .bind(upd.teaching_language.map(|l| l.as_str()))
    .bind(upd.daily_goal_minutes)
    .bind(upd.status)
    .execute(pool)
    .await
    .map_err(Error::internal)?
    .rows_affected();
    if affected == 0 {
        return Err(Error::NotFound("learning path"));
    }
    get_owned(pool, user_id, path_id).await
}

/// Switch the user's active learning path.
pub async fn activate(pool: &PgPool, user_id: Uuid, path_id: Uuid) -> Result<LearningPath, Error> {
    let path = get_owned(pool, user_id, path_id).await?;
    if path.status == "archived" {
        return Err(Error::Conflict("cannot activate an archived learning path"));
    }
    sqlx::query("UPDATE user_preferences SET active_learning_path_id = $2 WHERE user_id = $1")
        .bind(user_id)
        .bind(path_id)
        .execute(pool)
        .await
        .map_err(Error::internal)?;
    get_owned(pool, user_id, path_id).await
}

#[derive(Debug, Clone, Serialize)]
pub struct SkillMastery {
    pub skill: String,
    pub mastery: f32,
    pub confidence: f32,
    pub evidence_count: i32,
}

pub async fn skill_mastery(pool: &PgPool, path_id: Uuid) -> Result<Vec<SkillMastery>, Error> {
    let rows: Vec<(String, f32, f32, i32)> = sqlx::query_as(
        "SELECT m.skill, m.mastery, m.confidence, m.evidence_count
         FROM skill_mastery m JOIN skills s ON s.code = m.skill
         WHERE m.learning_path_id = $1 ORDER BY s.sort_order",
    )
    .bind(path_id)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    Ok(rows
        .into_iter()
        .map(
            |(skill, mastery, confidence, evidence_count)| SkillMastery {
                skill,
                mastery,
                confidence,
                evidence_count,
            },
        )
        .collect())
}

/// Apply one observation to a skill estimate (row-locked read-modify-write).
/// The update rule lives in `mozhi_adaptation::mastery` so it stays pure.
pub async fn observe_skill(
    pool: &PgPool,
    path_id: Uuid,
    skill: mozhi_core::Skill,
    score: f32,
    weight: f32,
) -> Result<(), Error> {
    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let (mastery, evidence): (f32, i32) = sqlx::query_as(
        "SELECT mastery, evidence_count FROM skill_mastery
         WHERE learning_path_id = $1 AND skill = $2 FOR UPDATE",
    )
    .bind(path_id)
    .bind(skill.as_str())
    .fetch_optional(&mut *tx)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("skill mastery"))?;

    let (m, c, n) = mozhi_adaptation::mastery::update(mastery, evidence, score, weight);
    sqlx::query(
        "UPDATE skill_mastery SET mastery = $3, confidence = $4, evidence_count = $5, updated_at = now()
         WHERE learning_path_id = $1 AND skill = $2",
    )
    .bind(path_id)
    .bind(skill.as_str())
    .bind(m)
    .bind(c)
    .bind(n)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;
    tx.commit().await.map_err(Error::internal)
}
