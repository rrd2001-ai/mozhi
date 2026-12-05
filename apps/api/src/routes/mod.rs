mod attempts;
mod auth;
mod conversations;
mod languages;
mod learning_paths;
mod lesson_sessions;
mod lessons;
mod me;
mod progress;

use axum::extract::State;
use axum::http::StatusCode;
use axum::middleware;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::rate_limit;
use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let auth_routes = Router::new()
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route_layer(middleware::from_fn_with_state(
            state.limiter.clone(),
            rate_limit::auth_limit,
        ));

    let app_routes = Router::new()
        .route("/me", get(me::get_me).delete(me::delete_me))
        .route("/languages", get(languages::list))
        .route(
            "/learning-paths",
            get(learning_paths::list).post(learning_paths::create),
        )
        .route(
            "/learning-paths/{id}",
            get(learning_paths::get).patch(learning_paths::update),
        )
        .route(
            "/learning-paths/{id}/activate",
            post(learning_paths::activate),
        )
        .route(
            "/learning-paths/{id}/course",
            get(lesson_sessions::course_map),
        )
        .route("/lessons/{id}", get(lessons::get))
        .route("/lesson-sessions", post(lesson_sessions::start))
        .route(
            "/lesson-sessions/{id}/complete",
            post(lesson_sessions::complete),
        )
        .route("/attempts", post(attempts::submit))
        .route("/scenarios", get(conversations::scenarios))
        .route("/conversations", post(conversations::start))
        .route("/conversations/{id}", get(conversations::get))
        .route(
            "/conversations/{id}/turns",
            post(conversations::submit_turn),
        )
        .route("/conversations/{id}/end", post(conversations::end))
        .route("/progress", get(progress::get))
        .route("/gamification", get(progress::gamification))
        .route_layer(middleware::from_fn_with_state(
            state.limiter.clone(),
            rate_limit::write_limit,
        ));

    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .nest("/api/v1", auth_routes.merge(app_routes))
        .with_state(state)
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

/// Readiness checks the database only. AI providers are deliberately not a
/// readiness dependency: lessons must keep working when they are down.
async fn ready(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "ready" }))),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "database_unavailable" })),
        ),
    }
}
