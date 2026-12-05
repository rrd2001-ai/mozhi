//! Conversation sessions with an on-device tutor.
//!
//! The model runs on the learner's device. For each turn the client:
//! 1. fetches [`context`] (learner profile, scenario, recent history);
//! 2. builds the prompt locally and runs the model;
//! 3. submits the learner text plus the structured [`TutorTurn`] to
//!    [`record_turn`].
//!
//! The server validates and sanitizes the turn, stores it idempotently (keyed
//! by `client_turn_id`), records learner errors and recurring-error patterns,
//! and leaves XP and mastery to the caller's deterministic code.

use chrono::{DateTime, Utc};
use mozhi_ai_tutor::{
    ConversationMode, CorrectionStyle, EngineInfo, LearnerContext, Scenario, TutorTurn,
    MAX_LEARNER_CHARS,
};
use mozhi_core::{Band, Error, LanguageCode};
use serde::Serialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Prior messages returned for prompt building.
const HISTORY_WINDOW: i64 = 20;

#[derive(Debug, Clone, Serialize)]
pub struct Session {
    pub id: Uuid,
    pub learning_path_id: Uuid,
    pub mode: ConversationMode,
    pub correction_style: CorrectionStyle,
    pub scenario_id: Option<Uuid>,
    pub status: String,
    pub teaching_language: LanguageCode,
    pub task_completed: bool,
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
    if let Some(id) = s.scenario_id {
        let published: Option<bool> = sqlx::query_scalar(
            "SELECT status = 'published' FROM conversation_scenarios WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(Error::internal)?;
        if published != Some(true) {
            return Err(Error::NotFound("scenario"));
        }
    }
    let row = sqlx::query(
        "INSERT INTO conversation_sessions
             (learning_path_id, scenario_id, mode, correction_style, band_at_start, teaching_language)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, started_at",
    )
    .bind(s.learning_path_id)
    .bind(s.scenario_id)
    .bind(s.mode.as_str())
    .bind(s.correction_style.as_str())
    .bind(band.as_str())
    .bind(teaching.as_str())
    .fetch_one(pool)
    .await
    .map_err(Error::internal)?;
    Ok(Session {
        id: row.get("id"),
        learning_path_id: s.learning_path_id,
        mode: s.mode,
        correction_style: s.correction_style,
        scenario_id: s.scenario_id,
        status: "active".into(),
        teaching_language: teaching,
        task_completed: false,
        started_at: row.get("started_at"),
    })
}

/// Session joined with its path and scenario, scoped to the owner.
pub struct OwnedSession {
    pub session: Session,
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
                s.teaching_language, COALESCE(s.task_completed, false) AS task_completed, s.started_at,
                p.source_language, p.target_language, p.proficiency_band,
                sc.id AS scenario_id, sc.slug AS scenario_slug, sc.brief AS scenario_brief,
                COALESCE(lt.title, le.title) AS scenario_title,
                COALESCE(lt.description, le.description) AS scenario_description
         FROM conversation_sessions s
         JOIN learning_paths p ON p.id = s.learning_path_id
         LEFT JOIN conversation_scenarios sc ON sc.id = s.scenario_id
         LEFT JOIN conversation_scenario_localizations lt
                ON lt.scenario_id = sc.id AND lt.teaching_language = s.teaching_language
         LEFT JOIN conversation_scenario_localizations le
                ON le.scenario_id = sc.id AND le.teaching_language = 'en'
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

    let teaching: LanguageCode = row.get::<String, _>("teaching_language").parse()?;
    let scenario_id: Option<Uuid> = row.get("scenario_id");

    Ok(OwnedSession {
        session: Session {
            id: row.get("id"),
            learning_path_id,
            mode: ConversationMode::parse(row.get("mode")),
            correction_style: CorrectionStyle::parse(row.get("correction_style")),
            scenario_id,
            status: row.get("status"),
            teaching_language: teaching,
            task_completed: row.get("task_completed"),
            started_at: row.get("started_at"),
        },
        persona: row.get("tutor_persona"),
        scenario: scenario_id.map(|id| Scenario {
            id,
            slug: row.get("scenario_slug"),
            brief: row
                .get::<Option<serde_json::Value>, _>("scenario_brief")
                .unwrap_or(serde_json::Value::Null),
            title: row.get("scenario_title"),
            description: row.get("scenario_description"),
        }),
        learner: LearnerContext {
            source_language: row.get::<String, _>("source_language").parse()?,
            target_language: row.get::<String, _>("target_language").parse()?,
            teaching_language: teaching,
            band: row.get::<String, _>("proficiency_band").parse()?,
            recurring_errors: recurring,
            focus_vocabulary: vec![],
        },
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct MessageView {
    pub id: Uuid,
    pub seq: i32,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
    /// Present on learner messages that were evaluated.
    pub feedback: Option<serde_json::Value>,
}

/// Everything a client needs to render a conversation and prompt its engine.
#[derive(Debug, Clone, Serialize)]
pub struct ConversationContext {
    pub session: Session,
    pub persona: String,
    pub learner: LearnerContext,
    pub scenario: Option<Scenario>,
    /// Most recent messages, oldest first.
    pub messages: Vec<MessageView>,
}

pub async fn context(pool: &PgPool, owned: OwnedSession) -> Result<ConversationContext, Error> {
    let mut messages: Vec<MessageView> = sqlx::query(
        "SELECT m.id, m.seq, m.role, m.content, m.created_at,
                CASE WHEN f.message_id IS NULL THEN NULL ELSE jsonb_build_object(
                    'understandable', f.understandable,
                    'natural_alternative', f.natural_alternative,
                    'explanation', f.explanation,
                    'scores', f.scores,
                    'corrections', COALESCE((
                        SELECT jsonb_agg(jsonb_build_object(
                                   'category', e.category, 'severity', e.severity,
                                   'error_code', e.error_code, 'excerpt', e.excerpt,
                                   'suggestion', e.correction) ORDER BY e.occurred_at)
                        FROM learner_errors e WHERE e.message_id = m.id), '[]'::jsonb)
                ) END AS feedback
         FROM conversation_messages m
         LEFT JOIN message_feedback f ON f.message_id = m.id
         WHERE m.session_id = $1 AND m.role <> 'system'
         ORDER BY m.seq DESC LIMIT $2",
    )
    .bind(owned.session.id)
    .bind(HISTORY_WINDOW)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?
    .into_iter()
    .map(|r| MessageView {
        id: r.get("id"),
        seq: r.get("seq"),
        role: r.get("role"),
        content: r.get("content"),
        created_at: r.get("created_at"),
        feedback: r.get("feedback"),
    })
    .collect();
    messages.reverse();
    Ok(ConversationContext {
        session: owned.session,
        persona: owned.persona,
        learner: owned.learner,
        scenario: owned.scenario,
        messages,
    })
}

pub struct ClientTurn {
    pub client_turn_id: Uuid,
    pub learner_text: String,
    pub turn: TutorTurn,
    pub engine: EngineInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct TurnResult {
    pub learner_message_id: Uuid,
    pub tutor_message_id: Uuid,
    /// The sanitized turn as stored (corrections capped by band).
    pub turn: TutorTurn,
    /// True when this client_turn_id was already stored; nothing changed.
    pub replayed: bool,
}

/// Store one client-evaluated turn. Idempotent on `client_turn_id`.
pub async fn record_turn(
    pool: &PgPool,
    user_id: Uuid,
    owned: &OwnedSession,
    t: ClientTurn,
) -> Result<TurnResult, Error> {
    let text = t.learner_text.trim();
    if text.is_empty() || text.chars().count() > MAX_LEARNER_CHARS {
        return Err(Error::Validation(format!(
            "learner_text must be 1-{MAX_LEARNER_CHARS} characters"
        )));
    }
    t.turn.validate()?;
    t.engine.validate()?;

    let session_id = owned.session.id;
    let path_id = owned.session.learning_path_id;
    let turn = t.turn.sanitize(owned.learner.band);

    // Replay: return what was stored the first time.
    if let Some((learner_id, tutor_id)) = existing_turn(pool, session_id, t.client_turn_id).await? {
        return Ok(TurnResult {
            learner_message_id: learner_id,
            tutor_message_id: tutor_id,
            turn,
            replayed: true,
        });
    }
    if owned.session.status != "active" {
        return Err(Error::Conflict("conversation has ended"));
    }

    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let learner_message_id = insert_message(
        &mut *tx,
        session_id,
        "learner",
        text,
        None,
        t.client_turn_id,
    )
    .await?;
    let tutor_message_id = insert_message(
        &mut *tx,
        session_id,
        "tutor",
        &turn.reply,
        Some(owned.learner.target_language),
        t.client_turn_id,
    )
    .await?;

    sqlx::query(
        "INSERT INTO message_feedback
             (message_id, understandable, natural_alternative, explanation, scores,
              model_provider, model_name, prompt_version, engine_kind)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $6)",
    )
    .bind(learner_message_id)
    .bind(turn.understandable)
    .bind(&turn.natural_alternative)
    .bind(turn.corrections.first().map(|c| c.explanation.as_str()))
    .bind(serde_json::to_value(&turn.scores).map_err(Error::internal)?)
    .bind(t.engine.kind.as_str())
    .bind(&t.engine.model)
    .bind(&t.engine.prompt_version)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;

    let lang = owned.learner.target_language.as_str();
    for c in &turn.corrections {
        let code = normalize_error_code(lang, c.category.as_str(), &c.error_code);
        sqlx::query(
            "INSERT INTO learner_errors
                 (learning_path_id, source, message_id, category, error_code, severity, excerpt, correction)
             VALUES ($1, 'conversation', $2, $3, $4, $5, $6, $7)",
        )
        .bind(path_id)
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
        .bind(path_id)
        .bind(&code)
        .bind(c.category.as_str())
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    }

    if turn.task_completed {
        sqlx::query("UPDATE conversation_sessions SET task_completed = TRUE WHERE id = $1")
            .bind(session_id)
            .execute(&mut *tx)
            .await
            .map_err(Error::internal)?;
    }

    sqlx::query(
        "INSERT INTO ai_usage_events (user_id, capability, provider, model, latency_ms, succeeded)
         VALUES ($1, 'chat', $2, $3, $4, true)",
    )
    .bind(user_id)
    .bind(t.engine.kind.as_str())
    .bind(&t.engine.model)
    .bind(t.engine.latency_ms.map(|v| v.min(i32::MAX as u32) as i32))
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?;

    match tx.commit().await {
        Ok(()) => {}
        // A concurrent retry of the same turn won the race: treat as replay.
        Err(e) if mozhi_database_unique(&e) => {
            if let Some((l, tu)) = existing_turn(pool, session_id, t.client_turn_id).await? {
                return Ok(TurnResult {
                    learner_message_id: l,
                    tutor_message_id: tu,
                    turn,
                    replayed: true,
                });
            }
            return Err(Error::internal(e));
        }
        Err(e) => return Err(Error::internal(e)),
    }

    Ok(TurnResult {
        learner_message_id,
        tutor_message_id,
        turn,
        replayed: false,
    })
}

fn mozhi_database_unique(e: &sqlx::Error) -> bool {
    matches!(e, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

async fn existing_turn(
    pool: &PgPool,
    session_id: Uuid,
    client_turn_id: Uuid,
) -> Result<Option<(Uuid, Uuid)>, Error> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT role, id FROM conversation_messages
         WHERE session_id = $1 AND client_turn_id = $2",
    )
    .bind(session_id)
    .bind(client_turn_id)
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    let learner = rows.iter().find(|(r, _)| r == "learner").map(|(_, id)| *id);
    let tutor = rows.iter().find(|(r, _)| r == "tutor").map(|(_, id)| *id);
    Ok(learner.zip(tutor))
}

/// End a session. Summaries are generated on the device in this design.
pub async fn end(pool: &PgPool, session_id: Uuid) -> Result<(), Error> {
    sqlx::query(
        "UPDATE conversation_sessions SET status = 'completed', ended_at = now()
         WHERE id = $1 AND status = 'active'",
    )
    .bind(session_id)
    .execute(pool)
    .await
    .map_err(Error::internal)?;
    Ok(())
}

async fn insert_message<'e, E>(
    exec: E,
    session_id: Uuid,
    role: &str,
    content: &str,
    lang: Option<LanguageCode>,
    client_turn_id: Uuid,
) -> Result<Uuid, Error>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    // seq from the current max; UNIQUE (session_id, seq) rejects a concurrent
    // duplicate rather than corrupting order.
    sqlx::query_scalar(
        "INSERT INTO conversation_messages (session_id, seq, role, content, language_code, client_turn_id)
         VALUES ($1, COALESCE((SELECT max(seq) FROM conversation_messages WHERE session_id = $1), 0) + 1,
                 $2, $3, $4, $5)
         RETURNING id",
    )
    .bind(session_id)
    .bind(role)
    .bind(content)
    .bind(lang.map(|l| l.as_str()))
    .bind(client_turn_id)
    .fetch_one(exec)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            Error::Conflict("another turn is being saved for this conversation; retry")
        }
        _ => Error::internal(e),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct ScenarioSummary {
    pub id: Uuid,
    pub slug: String,
    pub mode: ConversationMode,
    pub domain: Option<String>,
    pub min_band: String,
    pub max_band: String,
    pub is_premium: bool,
    pub title: String,
    pub description: String,
}

/// Published scenarios whose band range includes `band`, localized in the
/// teaching language (English fallback). Band codes sort lexicographically.
pub async fn scenarios(
    pool: &PgPool,
    band: Band,
    teaching: LanguageCode,
) -> Result<Vec<ScenarioSummary>, Error> {
    let rows = sqlx::query(
        "SELECT s.id, s.slug, s.mode, s.domain, s.min_band, s.max_band, s.is_premium,
                COALESCE(lt.title, le.title, s.slug) AS title,
                COALESCE(lt.description, le.description, '') AS description
         FROM conversation_scenarios s
         LEFT JOIN conversation_scenario_localizations lt
                ON lt.scenario_id = s.id AND lt.teaching_language = $2
         LEFT JOIN conversation_scenario_localizations le
                ON le.scenario_id = s.id AND le.teaching_language = 'en'
         WHERE s.status = 'published' AND s.min_band <= $1 AND s.max_band >= $1
         ORDER BY s.min_band, s.slug",
    )
    .bind(band.as_str())
    .bind(teaching.as_str())
    .fetch_all(pool)
    .await
    .map_err(Error::internal)?;
    Ok(rows
        .into_iter()
        .map(|r| ScenarioSummary {
            id: r.get("id"),
            slug: r.get("slug"),
            mode: ConversationMode::parse(r.get("mode")),
            domain: r.get("domain"),
            min_band: r.get("min_band"),
            max_band: r.get("max_band"),
            is_premium: r.get("is_premium"),
            title: r.get("title"),
            description: r.get("description"),
        })
        .collect())
}

/// Accept only `<lang>.<segment>[.<segment>]*` codes in lowercase ASCII;
/// anything else becomes `<lang>.<category>.other`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_from_engines_are_constrained() {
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
