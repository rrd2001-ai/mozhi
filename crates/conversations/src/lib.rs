//! Conversation sessions: orchestrates one learner turn end to end.
//!
//! 1. enforce ownership and the daily AI-turn entitlement;
//! 2. persist the learner message (so nothing is lost if the provider fails);
//! 3. build learner context (band, teaching language, recurring errors);
//! 4. call the tutor through the provider-independent trait;
//! 5. persist the reply, structured feedback and learner errors;
//! 6. return the turn. Mastery/XP updates are applied by the caller using the
//!    deterministic adaptation and gamification crates.

use std::sync::Arc;
use std::time::Instant;

use chrono::{DateTime, Utc};
use mozhi_ai_tutor::prompt::PROMPT_VERSION;
use mozhi_ai_tutor::{
    ConversationMode, CorrectionStyle, HistoryMessage, LanguageModel, LearnerContext, Role,
    Scenario, TutorError, TutorRequest, TutorTurn,
};
use mozhi_core::{Band, Error, LanguageCode};
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Max prior messages sent to the model.
const HISTORY_WINDOW: i64 = 20;
pub const MAX_MESSAGE_CHARS: usize = 1_000;

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub id: Uuid,
    pub learning_path_id: Uuid,
    pub mode: ConversationMode,
    pub scenario_id: Option<Uuid>,
    pub status: String,
    pub teaching_language: LanguageCode,
    pub started_at: DateTime<Utc>,
}

pub struct StartSession {
    pub learning_path_id: Uuid,
    pub mode: ConversationMode,
    pub scenario_id: Option<Uuid>,
    pub correction_style: CorrectionStyle,
}

/// Caller must have verified that the path belongs to the user.
pub async fn start(
    pool: &PgPool,
    band: Band,
    teaching: LanguageCode,
    s: StartSession,
) -> Result<Session, Error> {
    let style = match s.correction_style {
        CorrectionStyle::Inline => "inline",
        CorrectionStyle::EndOfTurn => "end_of_turn",
        CorrectionStyle::EndOfSession => "end_of_session",
    };
    let row = sqlx::query(
        "INSERT INTO conversation_sessions
             (learning_path_id, scenario_id, mode, correction_style, band_at_start, teaching_language)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, started_at",
    )
    .bind(s.learning_path_id)
    .bind(s.scenario_id)
    .bind(s.mode.as_str())
    .bind(style)
    .bind(band.as_str())
    .bind(teaching.as_str())
    .fetch_one(pool)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => {
            Error::NotFound("scenario")
        }
        _ => Error::internal(e),
    })?;
    Ok(Session {
        id: row.get("id"),
        learning_path_id: s.learning_path_id,
        mode: s.mode,
        scenario_id: s.scenario_id,
        status: "active".into(),
        teaching_language: teaching,
        started_at: row.get("started_at"),
    })
}

/// Session row joined with its path, scoped to the owner.
pub struct OwnedSession {
    pub session_id: Uuid,
    pub learning_path_id: Uuid,
    pub status: String,
    pub mode: String,
    pub correction_style: String,
    pub persona: String,
    pub scenario: Option<Scenario>,
    pub learner: LearnerContext,
}

pub async fn load_owned(
    pool: &PgPool,
    user_id: Uuid,
    session_id: Uuid,
) -> Result<OwnedSession, Error> {
    let row = sqlx::query(
        "SELECT s.id, s.learning_path_id, s.status, s.mode, s.correction_style, s.tutor_persona,
                s.teaching_language, p.source_language, p.target_language, p.proficiency_band,
                sc.slug AS scenario_slug, sc.brief AS scenario_brief
         FROM conversation_sessions s
         JOIN learning_paths p ON p.id = s.learning_path_id
         LEFT JOIN conversation_scenarios sc ON sc.id = s.scenario_id
         WHERE s.id = $1 AND p.user_id = $2",
    )
    .bind(session_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("conversation"))?;

    let learning_path_id: Uuid = row.get("learning_path_id");
    let recurring: Vec<String> = sqlx::query_scalar(
        "SELECT error_code FROM learner_error_patterns
         WHERE learning_path_id = $1 AND resolved_at IS NULL
         ORDER BY recent_occurrences DESC, last_seen_at DESC LIMIT 5",
    )
    .bind(learning_path_id)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;

    let scenario_slug: Option<String> = row.get("scenario_slug");
    let scenario_brief: Option<serde_json::Value> = row.get("scenario_brief");

    Ok(OwnedSession {
        session_id: row.get("id"),
        learning_path_id,
        status: row.get("status"),
        mode: row.get("mode"),
        correction_style: row.get("correction_style"),
        persona: row.get("tutor_persona"),
        scenario: scenario_slug.map(|slug| Scenario {
            slug,
            brief: scenario_brief.unwrap_or(serde_json::Value::Null),
        }),
        learner: LearnerContext {
            source_language: row.get::<String, _>("source_language").parse()?,
            target_language: row.get::<String, _>("target_language").parse()?,
            teaching_language: row.get::<String, _>("teaching_language").parse()?,
            band: row.get::<String, _>("proficiency_band").parse()?,
            recurring_errors: recurring,
            focus_vocabulary: vec![],
        },
    })
}

/// Daily AI-turn limit from `plan_entitlements` (NULL limit = unlimited).
pub async fn check_turn_quota(pool: &PgPool, user_id: Uuid) -> Result<(), Error> {
    let (used, limit): (i64, Option<i32>) = sqlx::query_as(
        "SELECT
            (SELECT count(*) FROM ai_usage_events
              WHERE user_id = $1 AND capability = 'chat' AND succeeded
                AND created_at >= date_trunc('day', now())),
            (SELECT pe.limit_value FROM plan_entitlements pe
              WHERE pe.entitlement = 'ai_turns_per_day'
                AND pe.plan = COALESCE(
                    (SELECT plan FROM subscriptions
                      WHERE user_id = $1 AND status IN ('active', 'trialing')
                      ORDER BY current_period_end DESC NULLS LAST LIMIT 1),
                    'free'))",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(Error::internal)?;
    match limit {
        Some(l) if used >= l as i64 => Err(Error::LimitExceeded("daily AI conversation turns")),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TurnResult {
    pub learner_message_id: Uuid,
    pub tutor_message_id: Uuid,
    pub turn: TutorTurn,
}

pub async fn take_turn(
    pool: &PgPool,
    tutor: &Arc<dyn LanguageModel>,
    user_id: Uuid,
    session: OwnedSession,
    learner_text: &str,
) -> Result<TurnResult, Error> {
    let text = learner_text.trim();
    if text.is_empty() || text.chars().count() > MAX_MESSAGE_CHARS {
        return Err(Error::Validation(format!(
            "message must be 1-{MAX_MESSAGE_CHARS} characters"
        )));
    }
    if session.status != "active" {
        return Err(Error::Conflict("conversation has ended"));
    }
    check_turn_quota(pool, user_id).await?;

    let history = load_history(pool, session.session_id).await?;
    let learner_message_id =
        insert_message(pool, session.session_id, "learner", text, None).await?;

    let request = TutorRequest {
        learner: session.learner.clone(),
        mode: parse_mode(&session.mode),
        correction_style: parse_style(&session.correction_style),
        persona: session.persona.clone(),
        scenario: session.scenario.clone(),
        history,
        learner_message: text.to_string(),
    };

    let started = Instant::now();
    let result = tutor.tutor_turn(request).await;
    let latency_ms = started.elapsed().as_millis() as i32;
    record_usage(pool, user_id, tutor.as_ref(), latency_ms, result.is_ok()).await?;

    let turn = result
        .map_err(|e| match e {
            TutorError::RateLimited | TutorError::Timeout | TutorError::Unavailable(_) => {
                Error::Unavailable("AI tutor")
            }
            TutorError::MalformedOutput(_) | TutorError::Refused => Error::Unavailable("AI tutor"),
        })?
        .sanitize(session.learner.band);

    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let tutor_message_id = insert_message(
        &mut *tx,
        session.session_id,
        "tutor",
        &turn.reply,
        Some(session.learner.target_language),
    )
    .await?;

    sqlx::query(
        "INSERT INTO message_feedback
             (message_id, understandable, natural_alternative, explanation, scores,
              model_provider, model_name, prompt_version)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(learner_message_id)
    .bind(turn.understandable)
    .bind(&turn.natural_alternative)
    .bind(turn.corrections.first().map(|c| c.explanation.as_str()))
    .bind(serde_json::to_value(&turn.scores).map_err(Error::internal)?)
    .bind(tutor.provider())
    .bind(tutor.model())
    .bind(PROMPT_VERSION)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;

    let lang = session.learner.target_language.as_str();
    for c in &turn.corrections {
        let code = normalize_error_code(lang, c.category.as_str(), &c.error_code);
        sqlx::query(
            "INSERT INTO learner_errors
                 (learning_path_id, source, message_id, category, error_code, severity, excerpt, correction)
             VALUES ($1, 'conversation', $2, $3, $4, $5, $6, $7)",
        )
        .bind(session.learning_path_id)
        .bind(learner_message_id)
        .bind(c.category.as_str())
        .bind(&code)
        .bind(c.severity.as_str())
        .bind(&c.excerpt)
        .bind(&c.suggestion)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;

        sqlx::query(
            "INSERT INTO learner_error_patterns
                 (learning_path_id, error_code, category, occurrences, recent_occurrences)
             VALUES ($1, $2, $3, 1, 1)
             ON CONFLICT (learning_path_id, error_code) DO UPDATE SET
                 occurrences = learner_error_patterns.occurrences + 1,
                 recent_occurrences = learner_error_patterns.recent_occurrences + 1,
                 last_seen_at = now(),
                 resolved_at = NULL",
        )
        .bind(session.learning_path_id)
        .bind(&code)
        .bind(c.category.as_str())
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    }

    if turn.task_completed {
        sqlx::query("UPDATE conversation_sessions SET task_completed = TRUE WHERE id = $1")
            .bind(session.session_id)
            .execute(&mut *tx)
            .await
            .map_err(Error::internal)?;
    }
    tx.commit().await.map_err(Error::internal)?;

    Ok(TurnResult {
        learner_message_id,
        tutor_message_id,
        turn,
    })
}

/// End a session and enqueue the summary job for the worker.
pub async fn end(pool: &PgPool, session_id: Uuid) -> Result<(), Error> {
    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let affected = sqlx::query(
        "UPDATE conversation_sessions SET status = 'completed', ended_at = now()
         WHERE id = $1 AND status = 'active'",
    )
    .bind(session_id)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?
    .rows_affected();
    if affected == 1 {
        sqlx::query(
            "INSERT INTO jobs (kind, payload, dedupe_key)
             VALUES ('session_summary', jsonb_build_object('session_id', $1::uuid), 'session_summary:' || $1::text)
             ON CONFLICT DO NOTHING",
        )
        .bind(session_id)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    }
    tx.commit().await.map_err(Error::internal)
}

async fn load_history(pool: &PgPool, session_id: Uuid) -> Result<Vec<HistoryMessage>, Error> {
    let mut rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT role, content FROM conversation_messages
         WHERE session_id = $1 AND role <> 'system'
         ORDER BY seq DESC LIMIT $2",
    )
    .bind(session_id)
    .bind(HISTORY_WINDOW)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    rows.reverse();
    Ok(rows
        .into_iter()
        .map(|(role, content)| HistoryMessage {
            role: if role == "learner" {
                Role::Learner
            } else {
                Role::Tutor
            },
            content,
        })
        .collect())
}

async fn insert_message<'e, E>(
    exec: E,
    session_id: Uuid,
    role: &str,
    content: &str,
    lang: Option<LanguageCode>,
) -> Result<Uuid, Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    // seq assigned from the current max; the UNIQUE (session_id, seq)
    // constraint rejects a concurrent duplicate rather than corrupting order.
    sqlx::query_scalar(
        "INSERT INTO conversation_messages (session_id, seq, role, content, language_code)
         VALUES ($1, COALESCE((SELECT max(seq) FROM conversation_messages WHERE session_id = $1), 0) + 1,
                 $2, $3, $4)
         RETURNING id",
    )
    .bind(session_id)
    .bind(role)
    .bind(content)
    .bind(lang.map(|l| l.as_str()))
    .fetch_one(exec)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            Error::Conflict("another message is being processed for this conversation")
        }
        _ => Error::internal(e),
    })
}

async fn record_usage(
    pool: &PgPool,
    user_id: Uuid,
    tutor: &dyn LanguageModel,
    latency_ms: i32,
    succeeded: bool,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO ai_usage_events (user_id, capability, provider, model, latency_ms, succeeded)
         VALUES ($1, 'chat', $2, $3, $4, $5)",
    )
    .bind(user_id)
    .bind(tutor.provider())
    .bind(tutor.model())
    .bind(latency_ms)
    .bind(succeeded)
    .execute(pool)
    .await
    .map_err(Error::internal)?;
    Ok(())
}

/// Accept only `<lang>.<segment>[.<segment>]*` codes in lowercase ASCII;
/// anything else from the model becomes `<lang>.<category>.other`.
pub fn normalize_error_code(lang: &str, category: &str, code: &str) -> String {
    let valid = code.len() <= 80
        && code.starts_with(&format!("{lang}."))
        && code.split('.').count() >= 2
        && code.split('.').all(|seg| {
            !seg.is_empty()
                && seg
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        });
    if valid {
        code.to_string()
    } else {
        format!("{lang}.{category}.other")
    }
}

pub fn parse_mode(s: &str) -> ConversationMode {
    match s {
        "guided" => ConversationMode::Guided,
        "role_play" => ConversationMode::RolePlay,
        "grammar_focus" => ConversationMode::GrammarFocus,
        "pronunciation" => ConversationMode::Pronunciation,
        "vocabulary_challenge" => ConversationMode::VocabularyChallenge,
        _ => ConversationMode::Free,
    }
}

fn parse_style(s: &str) -> CorrectionStyle {
    match s {
        "inline" => CorrectionStyle::Inline,
        "end_of_session" => CorrectionStyle::EndOfSession,
        _ => CorrectionStyle::EndOfTurn,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_from_models_are_constrained() {
        assert_eq!(
            normalize_error_code("en", "grammar", "en.article.missing"),
            "en.article.missing"
        );
        assert_eq!(
            normalize_error_code("en", "grammar", "EN.Article"),
            "en.grammar.other"
        );
        assert_eq!(
            normalize_error_code("en", "grammar", "ta.case.dative"),
            "en.grammar.other"
        );
        assert_eq!(
            normalize_error_code("en", "grammar", "en..x"),
            "en.grammar.other"
        );
        assert_eq!(
            normalize_error_code("en", "grammar", "'; DROP TABLE"),
            "en.grammar.other"
        );
    }
}
