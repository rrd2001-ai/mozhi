use crate::extract::Json;
use crate::extract::{Path, Query};
use axum::extract::State;
use axum::http::StatusCode;
use mozhi_ai_tutor::{ConversationMode, CorrectionStyle, EngineInfo, TutorTurn};
use mozhi_conversations::{
    ClientTurn, ConversationContext, ScenarioSummary, Session, StartSession, TurnResult,
};
use mozhi_core::{Error, Skill};
use mozhi_gamification::activity::{self, Activity, DayStatus};
use mozhi_gamification::ledger::{self, Award};
use mozhi_gamification::XpReason;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::ApiResult;
use crate::extract::AuthUser;
use crate::state::AppState;

/// Learner-model weight of on-device evaluations. Lower than exercise
/// grading (1.0): the server cannot verify the client ran the model honestly.
const CLIENT_EVIDENCE_WEIGHT: f32 = 0.25;

#[derive(Deserialize)]
pub struct ScenarioQuery {
    learning_path_id: Uuid,
}

pub async fn scenarios(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ScenarioQuery>,
) -> ApiResult<Json<Vec<ScenarioSummary>>> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, q.learning_path_id).await?;
    Ok(Json(
        mozhi_conversations::scenarios(&state.db, path.proficiency_band, path.teaching_language)
            .await?,
    ))
}

#[derive(Deserialize)]
pub struct StartRequest {
    learning_path_id: Uuid,
    mode: ConversationMode,
    scenario_id: Option<Uuid>,
    correction_style: Option<CorrectionStyle>,
}

pub async fn start(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<StartRequest>,
) -> ApiResult<(StatusCode, Json<Session>)> {
    let path = mozhi_learning::get_owned(&state.db, auth.id, req.learning_path_id).await?;
    if path.status != "active" {
        return Err(Error::Conflict("learning path is not active").into());
    }
    let needs_scenario = matches!(
        req.mode,
        ConversationMode::Guided | ConversationMode::RolePlay
    );
    if needs_scenario && req.scenario_id.is_none() {
        return Err(
            Error::Validation("guided and role_play modes require scenario_id".into()).into(),
        );
    }
    let session = mozhi_conversations::start(
        &state.db,
        path.proficiency_band,
        path.teaching_language,
        StartSession {
            learning_path_id: path.id,
            mode: req.mode,
            scenario_id: req.scenario_id,
            correction_style: req.correction_style.unwrap_or(CorrectionStyle::EndOfTurn),
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(session)))
}

/// Session, learner context, scenario and recent messages: everything the
/// on-device engine needs to build its prompt.
pub async fn get(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ConversationContext>> {
    let owned = mozhi_conversations::load_owned(&state.db, auth.id, id).await?;
    Ok(Json(mozhi_conversations::context(&state.db, owned).await?))
}

#[derive(Deserialize)]
pub struct TurnRequest {
    /// Client-generated; resubmitting the same id is a no-op.
    client_turn_id: Uuid,
    learner_text: String,
    turn: TutorTurn,
    engine: EngineInfo,
}

#[derive(Serialize)]
pub struct TurnResponse {
    #[serde(flatten)]
    result: TurnResult,
    xp_awarded: i32,
    day: Option<DayStatus>,
}

pub async fn submit_turn(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<TurnRequest>,
) -> ApiResult<Json<TurnResponse>> {
    let owned = mozhi_conversations::load_owned(&state.db, auth.id, id).await?;
    let path_id = owned.session.learning_path_id;
    let learner_text = req.learner_text.clone();
    let result = mozhi_conversations::record_turn(
        &state.db,
        auth.id,
        &owned,
        ClientTurn {
            client_turn_id: req.client_turn_id,
            learner_text: req.learner_text,
            turn: req.turn,
            engine: req.engine,
        },
    )
    .await?;

    if result.replayed {
        return Ok(Json(TurnResponse {
            result,
            xp_awarded: 0,
            day: None,
        }));
    }

    // XP for speaking up, regardless of mistakes; capped per day.
    let earned_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(amount), 0)::bigint FROM xp_transactions
         WHERE user_id = $1 AND reason = 'conversation_turn' AND created_at >= date_trunc('day', now())",
    )
    .bind(auth.id)
    .fetch_one(&state.db)
    .await
    .map_err(Error::internal)?;
    let xp = mozhi_gamification::conversation_turn_xp(&learner_text, earned_today as i32);
    let newly = ledger::award(
        &state.db,
        Award {
            user_id: auth.id,
            learning_path_id: Some(path_id),
            amount: xp,
            reason: XpReason::ConversationTurn,
            source_type: "conversation_message",
            source_id: result.learner_message_id,
            idempotency_key: format!("turn:{}", result.learner_message_id),
        },
    )
    .await?;

    let s = &result.turn.scores;
    for (skill, score) in [
        (Skill::Grammar, s.grammar),
        (Skill::Vocabulary, s.vocabulary),
        (Skill::Speaking, s.fluency),
    ] {
        mozhi_learning::observe_skill(&state.db, path_id, skill, score, CLIENT_EVIDENCE_WEIGHT)
            .await?;
    }

    // Only substantive turns count as active time.
    let day = if xp > 0 {
        let path = mozhi_learning::get_owned(&state.db, auth.id, path_id).await?;
        Some(
            activity::record(
                &state.db,
                auth.id,
                path.daily_goal_minutes,
                Activity {
                    seconds: activity::SECONDS_PER_TURN,
                    conversation_turns: 1,
                    ..Default::default()
                },
            )
            .await?,
        )
    } else {
        None
    };

    Ok(Json(TurnResponse {
        result,
        xp_awarded: if newly { xp } else { 0 },
        day,
    }))
}

pub async fn end(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let owned = mozhi_conversations::load_owned(&state.db, auth.id, id).await?;
    mozhi_conversations::end(&state.db, owned.session.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
