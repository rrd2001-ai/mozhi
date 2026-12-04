//! Lesson delivery for a specific learning direction.

use mozhi_core::{Error, LanguageCode};
use serde::Serialize;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct LessonView {
    pub id: Uuid,
    pub kind: String,
    pub estimated_minutes: i16,
    pub title: String,
    /// Explanation in the teaching language.
    pub explanation_md: Option<String>,
    pub teaching_language: LanguageCode,
    pub exercises: Vec<ExerciseView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExerciseView {
    pub id: Uuid,
    pub position: i16,
    pub kind: String,
    pub skill: String,
    pub instruction: String,
    pub hints: serde_json::Value,
    /// Prompt content with answer keys removed.
    pub prompt: serde_json::Value,
    /// Source-language form of the exercise's concept, when it has one.
    pub source_expression: Option<String>,
}

/// id, kind, estimated_minutes, target_language, title, explanation_md, used_language
type LessonHeader = (Uuid, String, i16, String, String, Option<String>, String);

#[derive(FromRow)]
struct ExerciseRow {
    id: Uuid,
    position: i16,
    kind: String,
    skill: String,
    content: serde_json::Value,
    instruction: Option<String>,
    hints: Option<serde_json::Value>,
    source_expression: Option<String>,
}

/// Keys that reveal answers and must never reach clients.
const ANSWER_KEYS: [&str; 3] = ["answer_index", "accepted", "answer"];

pub fn strip_answers(mut content: serde_json::Value) -> serde_json::Value {
    if let Some(obj) = content.as_object_mut() {
        for k in ANSWER_KEYS {
            obj.remove(k);
        }
        // match_pairs: shuffle is done client-side; send the two columns separately.
        if let Some(pairs) = obj.remove("pairs") {
            let (left, right): (Vec<_>, Vec<_>) = pairs
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some((p.get(0)?.clone(), p.get(1)?.clone())))
                .unzip();
            obj.insert("left".into(), left.into());
            obj.insert("right".into(), right.into());
        }
    }
    content
}

/// Load a published lesson for a learner. Falls back to the target language
/// for instructional text when no localization exists in the teaching
/// language (immersion), and reports which language was used.
pub async fn load_for_direction(
    pool: &PgPool,
    lesson_id: Uuid,
    source: LanguageCode,
    teaching: LanguageCode,
) -> Result<LessonView, Error> {
    let header: Option<LessonHeader> = sqlx::query_as(
        "SELECT l.id, l.kind, l.estimated_minutes, c.target_language,
                COALESCE(lt.title, lf.title) AS title,
                COALESCE(lt.explanation_md, lf.explanation_md) AS explanation_md,
                CASE WHEN lt.lesson_id IS NOT NULL THEN $2 ELSE c.target_language END AS used_lang
         FROM lessons l
         JOIN units u ON u.id = l.unit_id
         JOIN course_levels cl ON cl.id = u.level_id
         JOIN courses c ON c.id = cl.course_id AND c.status = 'published'
         LEFT JOIN lesson_localizations lt
                ON lt.lesson_id = l.id AND lt.teaching_language = $2 AND lt.status = 'published'
         LEFT JOIN lesson_localizations lf
                ON lf.lesson_id = l.id AND lf.teaching_language = c.target_language AND lf.status = 'published'
         WHERE l.id = $1 AND (lt.lesson_id IS NOT NULL OR lf.lesson_id IS NOT NULL)",
    )
    .bind(lesson_id)
    .bind(teaching.as_str())
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?;

    let (id, kind, estimated_minutes, _target, title, explanation_md, used_lang) =
        header.ok_or(Error::NotFound("lesson"))?;
    let used: LanguageCode = used_lang.parse()?;

    let rows: Vec<ExerciseRow> = sqlx::query_as(
        "SELECT e.id, e.position, e.kind, e.skill, e.content,
                el.instruction, el.hints,
                (SELECT le.text_native FROM localized_expressions le
                  WHERE le.concept_id = e.concept_id AND le.language_code = $3
                    AND le.status = 'published'
                  ORDER BY le.is_primary DESC LIMIT 1) AS source_expression
         FROM exercises e
         LEFT JOIN exercise_localizations el
                ON el.exercise_id = e.id AND el.teaching_language = $2 AND el.status = 'published'
         WHERE e.lesson_id = $1
         ORDER BY e.position",
    )
    .bind(lesson_id)
    .bind(used.as_str())
    .bind(source.as_str())
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;

    Ok(LessonView {
        id,
        kind,
        estimated_minutes,
        title,
        explanation_md,
        teaching_language: used,
        exercises: rows
            .into_iter()
            .map(|r| ExerciseView {
                id: r.id,
                position: r.position,
                kind: r.kind,
                skill: r.skill,
                instruction: r.instruction.unwrap_or_default(),
                hints: r.hints.unwrap_or_else(|| serde_json::json!([])),
                prompt: strip_answers(r.content),
                source_expression: r.source_expression,
            })
            .collect(),
    })
}

pub struct GradableExercise {
    pub kind: String,
    pub skill: String,
    pub content: serde_json::Value,
    pub target_language: LanguageCode,
}

/// Exercise definition (with answer key) for server-side grading.
pub async fn exercise_for_grading(
    pool: &PgPool,
    exercise_id: Uuid,
) -> Result<GradableExercise, Error> {
    let (kind, skill, content, target): (String, String, serde_json::Value, String) =
        sqlx::query_as(
            "SELECT e.kind, e.skill, e.content, c.target_language
         FROM exercises e
         JOIN lessons l ON l.id = e.lesson_id
         JOIN units u ON u.id = l.unit_id
         JOIN course_levels cl ON cl.id = u.level_id
         JOIN courses c ON c.id = cl.course_id
         WHERE e.id = $1",
        )
        .bind(exercise_id)
        .fetch_optional(pool)
        .await
        .map_err(Error::internal)?
        .ok_or(Error::NotFound("exercise"))?;
    Ok(GradableExercise {
        kind,
        skill,
        content,
        target_language: target.parse()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn answers_are_stripped() {
        let out = strip_answers(json!({"options": ["a", "b"], "answer_index": 1}));
        assert!(out.get("answer_index").is_none());
        let out = strip_answers(json!({"pairs": [["a", "x"], ["b", "y"]]}));
        assert!(out.get("pairs").is_none());
        assert_eq!(out["left"], json!(["a", "b"]));
    }
}
