//! Background worker consuming the PostgreSQL `jobs` table.
//!
//! Jobs are claimed with `FOR UPDATE SKIP LOCKED`, so any number of worker
//! processes can run safely. Failures retry with exponential backoff until
//! `max_attempts`, then move to `dead` for inspection.

use std::time::Duration;

use anyhow::Context;
use mozhi_config::Config;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let mut config = Config::from_env().context("loading configuration")?;
    config.database.run_migrations = false; // the API owns migrations
    let pool = mozhi_database::connect(&config.database).await?;
    let worker_id = format!("worker-{}", Uuid::new_v4());
    tracing::info!(%worker_id, "mozhi-worker started");

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            claimed = claim(&pool, &worker_id) => match claimed {
                Ok(Some(job)) => run(&pool, job).await,
                Ok(None) => tokio::time::sleep(Duration::from_secs(1)).await,
                Err(e) => {
                    tracing::error!(error = %e, "claiming job failed");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            }
        }
    }
    tracing::info!("mozhi-worker stopped");
    Ok(())
}

struct Job {
    id: Uuid,
    kind: String,
    payload: serde_json::Value,
    attempts: i32,
    max_attempts: i32,
}

async fn claim(pool: &PgPool, worker_id: &str) -> Result<Option<Job>, sqlx::Error> {
    let row = sqlx::query(
        "UPDATE jobs SET status = 'running', locked_at = now(), locked_by = $1, attempts = attempts + 1
         WHERE id = (
             SELECT id FROM jobs
             WHERE status = 'pending' AND run_at <= now()
             ORDER BY run_at
             FOR UPDATE SKIP LOCKED
             LIMIT 1)
         RETURNING id, kind, payload, attempts, max_attempts",
    )
    .bind(worker_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| Job {
        id: r.get("id"),
        kind: r.get("kind"),
        payload: r.get("payload"),
        attempts: r.get("attempts"),
        max_attempts: r.get("max_attempts"),
    }))
}

async fn run(pool: &PgPool, job: Job) {
    let result = dispatch(pool, &job).await;
    let update = match &result {
        Ok(()) => {
            sqlx::query("UPDATE jobs SET status = 'succeeded', finished_at = now() WHERE id = $1")
                .bind(job.id)
                .execute(pool)
                .await
        }
        Err(e) => {
            let dead = job.attempts >= job.max_attempts;
            tracing::warn!(job_id = %job.id, kind = %job.kind, error = %e, dead, "job failed");
            sqlx::query(
                "UPDATE jobs SET status = $2, last_error = $3, locked_at = NULL, locked_by = NULL,
                        run_at = now() + make_interval(secs => $4)
                 WHERE id = $1",
            )
            .bind(job.id)
            .bind(if dead { "dead" } else { "pending" })
            .bind(e.to_string())
            .bind(2f64.powi(job.attempts.min(10)) * 10.0)
            .execute(pool)
            .await
        }
    };
    if let Err(e) = update {
        tracing::error!(job_id = %job.id, error = %e, "failed to record job outcome");
    }
}

async fn dispatch(pool: &PgPool, job: &Job) -> anyhow::Result<()> {
    match job.kind.as_str() {
        // Phase 3: call LanguageModel::summarize and store conversation_sessions.summary.
        "session_summary" => {
            let id: Uuid = serde_json::from_value(job.payload["session_id"].clone())?;
            tracing::info!(session_id = %id, "session summary (not yet implemented)");
            Ok(())
        }
        // Phase 5: decay recent_occurrences so old mistakes stop driving recommendations.
        "decay_error_patterns" => {
            sqlx::query(
                "UPDATE learner_error_patterns SET recent_occurrences = floor(recent_occurrences * 0.7)
                 WHERE recent_occurrences > 0",
            )
            .execute(pool)
            .await?;
            Ok(())
        }
        other => anyhow::bail!("unknown job kind '{other}'"),
    }
}
