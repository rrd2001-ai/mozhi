mod attempts;
mod auth;
mod conversations;
mod languages;
mod learning_paths;
mod lessons;
mod me;
mod progress;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let v1 = Router::new()
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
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
        .route("/lessons/{id}", get(lessons::get))
        .route("/attempts", post(attempts::submit))
        .route("/conversations", post(conversations::start))
        .route(
            "/conversations/{id}/messages",
            post(conversations::send_message),
        )
        .route("/conversations/{id}/end", post(conversations::end))
        .route("/conversations/{id}/stream", get(conversations::stream))
        .route("/progress", get(progress::get))
        .route("/gamification", get(progress::gamification));

    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .nest("/api/v1", v1)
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
