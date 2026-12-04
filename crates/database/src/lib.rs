//! PostgreSQL connection pool and embedded migrations.
//!
//! Queries use runtime-checked `sqlx::query*` functions so the workspace builds
//! without a live database. Once the schema stabilises, switch hot paths to the
//! compile-time `query!` macros with `cargo sqlx prepare` (offline mode in CI).

use std::time::Duration;

use mozhi_config::DatabaseConfig;
use sqlx::postgres::{PgPool, PgPoolOptions};

pub use sqlx::{PgPool as Pool, Postgres, Transaction};

/// Migrations from the workspace `migrations/` directory, embedded at compile time.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

pub async fn connect(cfg: &DatabaseConfig) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(cfg.max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.url)
        .await?;

    if cfg.run_migrations {
        tracing::info!("running database migrations");
        MIGRATOR.run(&pool).await?;
    }
    Ok(pool)
}

/// True when the error is a unique-constraint violation (SQLSTATE 23505).
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}
