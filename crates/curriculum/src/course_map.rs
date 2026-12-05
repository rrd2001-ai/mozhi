//! Course map: levels → units → lessons with lock state for one path.
//!
//! Lock rule: lessons are ordered by (level, unit, lesson) position. The first
//! lesson is unlocked; every other lesson unlocks when the one before it is
//! completed. Completed lessons stay open for replay.

use std::collections::HashMap;

use mozhi_core::{Error, LanguageCode};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonState {
    Locked,
    Unlocked,
    Completed,
}

#[derive(Debug, Clone, Serialize)]
pub struct LessonNode {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub estimated_minutes: i16,
    pub state: LessonState,
    pub best_score: Option<f32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UnitNode {
    pub id: Uuid,
    pub title: String,
    pub communicative_goal: String,
    pub lessons: Vec<LessonNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LevelNode {
    pub band: String,
    pub units: Vec<UnitNode>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CourseMap {
    pub course_id: Option<Uuid>,
    pub target_language: LanguageCode,
    pub levels: Vec<LevelNode>,
    /// First lesson that is unlocked and not completed.
    pub next_lesson_id: Option<Uuid>,
}

#[derive(FromRow)]
struct Row {
    course_id: Uuid,
    band: String,
    unit_id: Uuid,
    unit_title: String,
    communicative_goal: String,
    lesson_id: Uuid,
    kind: String,
    lesson_title: String,
    estimated_minutes: i16,
}

/// `progress`: lesson id → best score, for completed lessons of this path.
pub async fn load(
    pool: &PgPool,
    target: LanguageCode,
    teaching: LanguageCode,
    progress: &HashMap<Uuid, Option<f32>>,
) -> Result<CourseMap, Error> {
    // Only lessons with a published localization (teaching or target
    // language) are shown, so the map never leads to an unrenderable lesson.
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT c.id AS course_id, cl.band, u.id AS unit_id,
                COALESCE(ut.title, uf.title, u.slug) AS unit_title, u.communicative_goal,
                l.id AS lesson_id, l.kind,
                COALESCE(lt.title, lf.title) AS lesson_title, l.estimated_minutes
         FROM courses c
         JOIN course_levels cl ON cl.course_id = c.id
         JOIN units u ON u.level_id = cl.id
         JOIN lessons l ON l.unit_id = u.id
         LEFT JOIN unit_localizations ut ON ut.unit_id = u.id AND ut.teaching_language = $2 AND ut.status = 'published'
         LEFT JOIN unit_localizations uf ON uf.unit_id = u.id AND uf.teaching_language = $1 AND uf.status = 'published'
         LEFT JOIN lesson_localizations lt ON lt.lesson_id = l.id AND lt.teaching_language = $2 AND lt.status = 'published'
         LEFT JOIN lesson_localizations lf ON lf.lesson_id = l.id AND lf.teaching_language = $1 AND lf.status = 'published'
         WHERE c.target_language = $1 AND c.status = 'published'
           AND (lt.lesson_id IS NOT NULL OR lf.lesson_id IS NOT NULL)
         ORDER BY cl.position, u.position, l.position",
    )
    .bind(target.as_str())
    .bind(teaching.as_str())
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;

    Ok(build(target, rows, progress))
}

fn build(target: LanguageCode, rows: Vec<Row>, progress: &HashMap<Uuid, Option<f32>>) -> CourseMap {
    let course_id = rows.first().map(|r| r.course_id);
    let mut levels: Vec<LevelNode> = Vec::new();
    let mut prev_completed = true; // the first lesson is always unlocked
    let mut next_lesson_id = None;

    for r in rows {
        let completed = progress.contains_key(&r.lesson_id);
        let state = if completed {
            LessonState::Completed
        } else if prev_completed {
            LessonState::Unlocked
        } else {
            LessonState::Locked
        };
        if state == LessonState::Unlocked && next_lesson_id.is_none() {
            next_lesson_id = Some(r.lesson_id);
        }
        prev_completed = completed;

        if levels.last().map(|l| l.band != r.band).unwrap_or(true) {
            levels.push(LevelNode {
                band: r.band.clone(),
                units: Vec::new(),
            });
        }
        let level = levels.last_mut().expect("just pushed");
        if level
            .units
            .last()
            .map(|u| u.id != r.unit_id)
            .unwrap_or(true)
        {
            level.units.push(UnitNode {
                id: r.unit_id,
                title: r.unit_title.clone(),
                communicative_goal: r.communicative_goal.clone(),
                lessons: Vec::new(),
            });
        }
        level
            .units
            .last_mut()
            .expect("just pushed")
            .lessons
            .push(LessonNode {
                id: r.lesson_id,
                kind: r.kind,
                title: r.lesson_title,
                estimated_minutes: r.estimated_minutes,
                state,
                best_score: progress.get(&r.lesson_id).copied().flatten(),
            });
    }

    CourseMap {
        course_id,
        target_language: target,
        levels,
        next_lesson_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(unit: u128, lesson: u128) -> Row {
        Row {
            course_id: Uuid::from_u128(1),
            band: "A1".into(),
            unit_id: Uuid::from_u128(unit),
            unit_title: "u".into(),
            communicative_goal: "g".into(),
            lesson_id: Uuid::from_u128(lesson),
            kind: "core".into(),
            lesson_title: "l".into(),
            estimated_minutes: 5,
        }
    }

    #[test]
    fn locks_follow_completion_order() {
        let rows = vec![row(10, 1), row(10, 2), row(20, 3), row(20, 4)];
        let mut progress = HashMap::new();
        progress.insert(Uuid::from_u128(1), Some(1.0));
        let map = build(LanguageCode::En, rows, &progress);
        let states: Vec<LessonState> = map.levels[0]
            .units
            .iter()
            .flat_map(|u| u.lessons.iter().map(|l| l.state))
            .collect();
        assert_eq!(
            states,
            [
                LessonState::Completed,
                LessonState::Unlocked,
                LessonState::Locked,
                LessonState::Locked
            ]
        );
        assert_eq!(map.next_lesson_id, Some(Uuid::from_u128(2)));
        assert_eq!(map.levels[0].units.len(), 2);
    }

    #[test]
    fn empty_course() {
        let map = build(LanguageCode::Te, vec![], &HashMap::new());
        assert!(map.levels.is_empty());
        assert_eq!(map.next_lesson_id, None);
    }
}
