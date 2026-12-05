//! End-to-end API tests against a real PostgreSQL database.
//!
//! Each `#[sqlx::test]` gets a fresh database with all migrations applied.
//! Requires DATABASE_URL pointing at a role that can create databases:
//!
//!   DATABASE_URL=postgres:///postgres?host=/tmp cargo test -p mozhi-api --features db-tests
#![cfg(feature = "db-tests")]

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use mozhi_api::rate_limit::RateLimiter;
use mozhi_api::{router, AppState};
use mozhi_auth::TokenIssuer;
use mozhi_config::AuthConfig;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

const SEED: &str = include_str!("../../../config/seed/dev_seed.sql");
const LESSON: &str = "00000000-0000-4000-8000-000000000103";
const EX_MC: &str = "00000000-0000-4000-8000-000000000201";
const EX_TR: &str = "00000000-0000-4000-8000-000000000202";
const SCENARIO: &str = "00000000-0000-4000-8000-000000000301";

struct Api {
    app: Router,
    token: Option<String>,
}

impl Api {
    async fn new(pool: PgPool) -> Self {
        sqlx::raw_sql(SEED).execute(&pool).await.expect("seed");
        let state = AppState {
            db: pool,
            tokens: TokenIssuer::new(&AuthConfig {
                jwt_secret: "integration-test-secret-of-at-least-32-bytes".into(),
                jwt_issuer: "mozhi-test".into(),
                access_token_ttl: Duration::from_secs(900),
                refresh_token_ttl: Duration::from_secs(3600),
            }),
            limiter: RateLimiter::new(false),
        };
        Self {
            app: router(state),
            token: None,
        }
    }

    async fn call(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(t) = &self.token {
            req = req.header("authorization", format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header("content-type", "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .unwrap();
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, value)
    }

    async fn get(&self, uri: &str) -> (StatusCode, Value) {
        self.call("GET", uri, None).await
    }

    async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        self.call("POST", uri, Some(body)).await
    }

    async fn register(&mut self, email: &str) -> Value {
        let (s, v) = self
            .post(
                "/api/v1/auth/register",
                json!({"email": email, "password": "integration-pass", "display_name": "Test", "familiar_language": "ta"}),
            )
            .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        self.token = Some(v["tokens"]["access_token"].as_str().unwrap().to_string());
        v
    }

    async fn ta_en_path(&self) -> String {
        let (s, v) = self
            .post(
                "/api/v1/learning-paths",
                json!({"direction": {"source": "ta", "target": "en"}}),
            )
            .await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        v["id"].as_str().unwrap().to_string()
    }
}

fn tutor_turn(reply: &str) -> Value {
    json!({
        "reply": reply,
        "understandable": true,
        "natural_alternative": "I'd like one dosa and a coffee, please.",
        "corrections": [
            {"category": "natural_expression", "severity": "minor", "error_code": "en.politeness.want_vs_would_like",
             "excerpt": "I want", "suggestion": "I'd like", "explanation": "மரியாதையாக"},
            {"category": "grammar", "severity": "major", "error_code": "NOT A CODE",
             "excerpt": "coffee", "suggestion": "a coffee", "explanation": "article"},
            {"category": "spelling", "severity": "minor", "error_code": "en.spelling.other",
             "excerpt": "x", "suggestion": "y", "explanation": "z"}
        ],
        "scores": {"grammar": 0.6, "vocabulary": 0.9, "fluency": 0.7, "task": 0.5},
        "task_completed": false
    })
}

fn engine() -> Value {
    json!({"kind": "webllm", "model": "Qwen3-1.7B-q4f16_1-MLC", "prompt_version": "tutor-v1", "latency_ms": 1200})
}

#[sqlx::test(migrations = "../../migrations")]
async fn languages_list_twelve_directions(pool: PgPool) {
    let api = Api::new(pool).await;
    let (s, v) = api.get("/api/v1/languages").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["languages"].as_array().unwrap().len(), 4);
    let dirs = v["directions"].as_array().unwrap();
    assert_eq!(dirs.len(), 12);
    let available: Vec<_> = dirs
        .iter()
        .filter(|d| d["content_available"] == true)
        .collect();
    assert_eq!(available.len(), 1, "only ta->en has seed content");
}

#[sqlx::test(migrations = "../../migrations")]
async fn path_rules_and_ownership(pool: PgPool) {
    let mut api = Api::new(pool).await;
    api.register("owner@example.test").await;
    let path = api.ta_en_path().await;

    let (s, _) = api
        .post(
            "/api/v1/learning-paths",
            json!({"direction": {"source": "ta", "target": "en"}}),
        )
        .await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = api
        .post(
            "/api/v1/learning-paths",
            json!({"direction": {"source": "hi", "target": "hi"}}),
        )
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // A second user cannot see the first user's path.
    api.register("intruder@example.test").await;
    let (s, v) = api.get(&format!("/api/v1/learning-paths/{path}")).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert_eq!(v["error"]["code"], "not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn lesson_flow_course_map_and_streak(pool: PgPool) {
    let mut api = Api::new(pool).await;
    api.register("learner@example.test").await;
    let path = api.ta_en_path().await;

    // Course map: first lesson unlocked.
    let (s, map) = api
        .get(&format!("/api/v1/learning-paths/{path}/course"))
        .await;
    assert_eq!(s, StatusCode::OK, "{map}");
    let lesson = &map["levels"][0]["units"][0]["lessons"][0];
    assert_eq!(lesson["state"], "unlocked");
    assert_eq!(lesson["title"], "வணக்கமும் காபியும்");
    assert_eq!(map["next_lesson_id"], LESSON);

    // Lesson view: Tamil instructions, no answer keys.
    let (s, view) = api
        .get(&format!("/api/v1/lessons/{LESSON}?learning_path_id={path}"))
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(view["teaching_language"], "ta");
    assert!(view["exercises"][0]["prompt"].get("answer_index").is_none());
    assert_eq!(
        view["exercises"][1]["source_expression"],
        "எனக்கு ஒரு காபி வேண்டும்."
    );

    // Completing before answering anything is refused.
    let (_, session) = api
        .post(
            "/api/v1/lesson-sessions",
            json!({"learning_path_id": path, "lesson_id": LESSON}),
        )
        .await;
    let sid = session["id"].as_str().unwrap().to_string();
    let (s, _) = api
        .post(
            &format!("/api/v1/lesson-sessions/{sid}/complete"),
            json!({}),
        )
        .await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Answer both exercises; replay one (idempotent).
    let a1 = Uuid::new_v4();
    let attempt = |ex: &str, id: Uuid, resp: Value| {
        json!({"learning_path_id": path, "exercise_id": ex, "lesson_session_id": sid,
               "client_attempt_id": id, "response": resp})
    };
    let (s, r) = api
        .post(
            "/api/v1/attempts",
            attempt(EX_MC, a1, json!({"choice_index": 0})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["is_correct"], true);
    assert_eq!(r["xp_awarded"], 2);
    let (_, r) = api
        .post(
            "/api/v1/attempts",
            attempt(EX_MC, a1, json!({"choice_index": 0})),
        )
        .await;
    assert_eq!(r["replayed"], true);
    assert_eq!(r["xp_awarded"], 0);
    let (_, r) = api
        .post(
            "/api/v1/attempts",
            attempt(
                EX_TR,
                Uuid::new_v4(),
                json!({"text": "i would like a coffee please"}),
            ),
        )
        .await;
    assert_eq!(r["is_correct"], true);

    // Complete: perfect score → 15 XP, 6 minutes ≥ ... goal is 10 min, so not met yet.
    let (s, c) = api
        .post(
            &format!("/api/v1/lesson-sessions/{sid}/complete"),
            json!({}),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["session"]["score"], 1.0);
    assert_eq!(c["xp_awarded"], 15);
    assert_eq!(c["day"]["active_seconds"], 360);
    assert_eq!(c["day"]["goal_met"], false);

    // Completing twice awards nothing more.
    let (_, again) = api
        .post(
            &format!("/api/v1/lesson-sessions/{sid}/complete"),
            json!({}),
        )
        .await;
    assert_eq!(again["xp_awarded"], 0);

    // Attempts can't target a completed session.
    let (s, _) = api
        .post(
            "/api/v1/attempts",
            attempt(EX_MC, Uuid::new_v4(), json!({"choice_index": 0})),
        )
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // Second play-through reaches 12 min ≥ 10 min goal: streak starts.
    let (_, s2) = api
        .post(
            "/api/v1/lesson-sessions",
            json!({"learning_path_id": path, "lesson_id": LESSON}),
        )
        .await;
    let sid2 = s2["id"].as_str().unwrap();
    api.post(
        "/api/v1/attempts",
        json!({"learning_path_id": path, "exercise_id": EX_MC, "lesson_session_id": sid2,
               "client_attempt_id": Uuid::new_v4(), "response": {"choice_index": 2}}),
    )
    .await;
    let (_, c2) = api
        .post(
            &format!("/api/v1/lesson-sessions/{sid2}/complete"),
            json!({}),
        )
        .await;
    assert_eq!(
        c2["session"]["score"], 0.0,
        "1 wrong of 2 exercises, 1 skipped"
    );
    assert_eq!(c2["day"]["goal_just_met"], true);
    assert_eq!(c2["day"]["current_streak"], 1);

    let (_, map) = api
        .get(&format!("/api/v1/learning-paths/{path}/course"))
        .await;
    assert_eq!(
        map["levels"][0]["units"][0]["lessons"][0]["state"],
        "completed"
    );
    assert_eq!(
        map["levels"][0]["units"][0]["lessons"][0]["best_score"],
        1.0
    );

    let (_, g) = api.get("/api/v1/gamification").await;
    assert_eq!(g["current_streak"], 1);
    assert_eq!(g["today_active_seconds"], 720);
}

#[sqlx::test(migrations = "../../migrations")]
async fn client_evaluated_conversation_turns(pool: PgPool) {
    let mut api = Api::new(pool.clone()).await;
    api.register("talker@example.test").await;
    let path = api.ta_en_path().await;

    let (s, list) = api
        .get(&format!("/api/v1/scenarios?learning_path_id={path}"))
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(list[0]["title"], "உணவகத்தில் ஆர்டர் செய்தல்");

    let (s, _) = api
        .post(
            "/api/v1/conversations",
            json!({"learning_path_id": path, "mode": "role_play"}),
        )
        .await;
    assert_eq!(
        s,
        StatusCode::UNPROCESSABLE_ENTITY,
        "role_play needs a scenario"
    );

    let (s, conv) = api
        .post(
            "/api/v1/conversations",
            json!({"learning_path_id": path, "mode": "role_play", "scenario_id": SCENARIO}),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{conv}");
    let cid = conv["id"].as_str().unwrap().to_string();

    // Context for prompt building.
    let (_, ctx) = api.get(&format!("/api/v1/conversations/{cid}")).await;
    assert_eq!(ctx["learner"]["teaching_language"], "ta");
    assert_eq!(ctx["learner"]["band"], "A1");
    assert_eq!(
        ctx["scenario"]["brief"]["tutor_role"],
        "waiter at a South Indian restaurant"
    );
    assert_eq!(ctx["messages"].as_array().unwrap().len(), 0);

    let turn_id = Uuid::new_v4();
    let body = json!({"client_turn_id": turn_id, "learner_text": "I want one dosa and coffee.",
                      "turn": tutor_turn("Sure! One dosa and a coffee."), "engine": engine()});
    let (s, r) = api
        .post(&format!("/api/v1/conversations/{cid}/turns"), body.clone())
        .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["replayed"], false);
    assert_eq!(r["xp_awarded"], 3);
    // A1 learners get at most 2 corrections, most severe first.
    let corrections = r["turn"]["corrections"].as_array().unwrap();
    assert_eq!(corrections.len(), 2);
    assert_eq!(corrections[0]["severity"], "major");
    assert_eq!(r["day"]["active_seconds"], 45);

    // Replay is a no-op.
    let (_, again) = api
        .post(&format!("/api/v1/conversations/{cid}/turns"), body)
        .await;
    assert_eq!(again["replayed"], true);
    assert_eq!(again["xp_awarded"], 0);

    // Invalid engine output is rejected, nothing stored.
    let (s, _) = api
        .post(
            &format!("/api/v1/conversations/{cid}/turns"),
            json!({"client_turn_id": Uuid::new_v4(), "learner_text": "hello there",
                   "turn": tutor_turn("   "), "engine": engine()}),
        )
        .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);

    // Stored errors: invalid code normalized, patterns counted once.
    let codes: Vec<String> =
        sqlx::query_scalar("SELECT error_code FROM learner_errors ORDER BY error_code")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        codes,
        ["en.grammar.other", "en.politeness.want_vs_would_like"]
    );

    let (_, ctx) = api.get(&format!("/api/v1/conversations/{cid}")).await;
    let msgs = ctx["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0]["role"], "learner");
    assert_eq!(
        msgs[0]["feedback"]["corrections"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        ctx["learner"]["recurring_errors"].as_array().unwrap().len(),
        2
    );

    let (s, _) = api
        .post(&format!("/api/v1/conversations/{cid}/end"), json!({}))
        .await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = api
        .post(
            &format!("/api/v1/conversations/{cid}/turns"),
            json!({"client_turn_id": Uuid::new_v4(), "learner_text": "one more please",
                   "turn": tutor_turn("ok"), "engine": engine()}),
        )
        .await;
    assert_eq!(s, StatusCode::CONFLICT);
}

#[sqlx::test(migrations = "../../migrations")]
async fn refresh_rotation_and_reuse_detection(pool: PgPool) {
    let mut api = Api::new(pool).await;
    let reg = api.register("rotate@example.test").await;
    let old = reg["tokens"]["refresh_token"].as_str().unwrap();
    let (s, new) = api
        .post("/api/v1/auth/refresh", json!({"refresh_token": old}))
        .await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = api
        .post("/api/v1/auth/refresh", json!({"refresh_token": old}))
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = api
        .post(
            "/api/v1/auth/refresh",
            json!({"refresh_token": new["refresh_token"]}),
        )
        .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "reuse revokes the family");
}

#[sqlx::test(migrations = "../../migrations")]
async fn auth_endpoints_are_rate_limited(pool: PgPool) {
    let api = Api::new(pool).await;
    let mut last = StatusCode::OK;
    for _ in 0..11 {
        (last, _) = api
            .post(
                "/api/v1/auth/login",
                json!({"email": "nobody@example.test", "password": "whatever-pass"}),
            )
            .await;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}
