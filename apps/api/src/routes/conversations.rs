use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use mozhi_ai_tutor::{ConversationMode, CorrectionStyle};
use mozhi_conversations::{Session, StartSession, TurnResult};
use mozhi_core::{Error, Skill};
use mozhi_gamification::ledger::{self, Award};
use mozhi_gamification::XpReason;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::extract::AuthUser;
use crate::state::AppState;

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

#[derive(Deserialize)]
pub struct MessageRequest {
    text: String,
}

#[derive(Serialize)]
pub struct MessageResponse {
    #[serde(flatten)]
    result: TurnResult,
    xp_awarded: i32,
}

pub async fn send_message(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<MessageRequest>,
) -> ApiResult<Json<MessageResponse>> {
    Ok(Json(run_turn(&state, auth, id, &req.text).await?))
}

/// One learner turn, shared by the REST and WebSocket transports.
async fn run_turn(
    state: &AppState,
    auth: AuthUser,
    session_id: Uuid,
    text: &str,
) -> Result<MessageResponse, ApiError> {
    let session = mozhi_conversations::load_owned(&state.db, auth.id, session_id).await?;
    let path_id = session.learning_path_id;
    let result =
        mozhi_conversations::take_turn(&state.db, &state.tutor, auth.id, session, text).await?;

    // XP for speaking up, regardless of mistakes; capped per day.
    let earned_today: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(amount), 0)::bigint FROM xp_transactions
         WHERE user_id = $1 AND reason = 'conversation_turn' AND created_at >= date_trunc('day', now())",
    )
    .bind(auth.id)
    .fetch_one(&state.db)
    .await
    .map_err(Error::internal)?;
    let xp = mozhi_gamification::conversation_turn_xp(text, earned_today as i32);
    ledger::award(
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

    // AI scores are advisory evidence: low weight in the learner model.
    let s = &result.turn.scores;
    for (skill, score) in [
        (Skill::Grammar, s.grammar),
        (Skill::Vocabulary, s.vocabulary),
        (Skill::Speaking, s.fluency),
    ] {
        mozhi_learning::observe_skill(&state.db, path_id, skill, score, 0.5).await?;
    }

    Ok(MessageResponse {
        result,
        xp_awarded: xp,
    })
}

pub async fn end(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let session = mozhi_conversations::load_owned(&state.db, auth.id, id).await?;
    mozhi_conversations::end(&state.db, session.session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// WebSocket transport.
//
// Browsers cannot set an Authorization header on a WebSocket, and tokens in
// URLs end up in logs, so the first frame must be
//   {"type":"auth","access_token":"..."}
// within 10 seconds. Then:
//   client -> {"type":"message","text":"..."}
//   server -> {"type":"turn", ...MessageResponse}
//   server -> {"type":"error","code":"...","message":"..."}
// Token-level streaming ({"type":"delta"}) is added with streaming providers.

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientFrame {
    Auth { access_token: String },
    Message { text: String },
    Ping,
}

pub async fn stream(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_message_size(16 * 1024)
        .on_upgrade(move |socket| handle_socket(state, id, socket))
}

async fn handle_socket(state: AppState, session_id: Uuid, mut socket: WebSocket) {
    let auth = match tokio::time::timeout(Duration::from_secs(10), socket.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => match serde_json::from_str::<ClientFrame>(t.as_str()) {
            Ok(ClientFrame::Auth { access_token }) => {
                match state.tokens.verify_access(&access_token) {
                    Ok(c) => AuthUser { id: c.sub },
                    Err(_) => return close_with_error(socket, "unauthorized").await,
                }
            }
            _ => return close_with_error(socket, "unauthorized").await,
        },
        _ => return close_with_error(socket, "unauthorized").await,
    };
    // Check ownership before accepting messages.
    if mozhi_conversations::load_owned(&state.db, auth.id, session_id)
        .await
        .is_err()
    {
        return close_with_error(socket, "not_found").await;
    }
    let _ = send_json(&mut socket, serde_json::json!({"type": "ready"})).await;

    while let Some(Ok(msg)) = socket.recv().await {
        let Message::Text(t) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };
        let reply = match serde_json::from_str::<ClientFrame>(t.as_str()) {
            Ok(ClientFrame::Message { text }) => {
                match run_turn(&state, auth, session_id, &text).await {
                    Ok(r) => {
                        let mut v = serde_json::to_value(r).unwrap_or_default();
                        v["type"] = "turn".into();
                        v
                    }
                    Err(ApiError(e)) => {
                        serde_json::json!({"type": "error", "code": e.code(), "message": public_message(&e)})
                    }
                }
            }
            Ok(ClientFrame::Ping) => serde_json::json!({"type": "pong"}),
            Ok(ClientFrame::Auth { .. }) | Err(_) => {
                serde_json::json!({"type": "error", "code": "validation_failed", "message": "unexpected frame"})
            }
        };
        if send_json(&mut socket, reply).await.is_err() {
            break;
        }
    }
}

fn public_message(e: &Error) -> String {
    match e {
        Error::Internal(_) => "internal server error".into(),
        other => other.to_string(),
    }
}

async fn send_json(socket: &mut WebSocket, v: serde_json::Value) -> Result<(), axum::Error> {
    socket.send(Message::Text(v.to_string().into())).await
}

async fn close_with_error(mut socket: WebSocket, code: &str) {
    let _ = send_json(
        &mut socket,
        serde_json::json!({"type": "error", "code": code}),
    )
    .await;
    let _ = socket.send(Message::Close(None)).await;
}
