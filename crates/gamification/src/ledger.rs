//! Append-only XP ledger. `idempotency_key` makes awards exactly-once even
//! when requests are retried or offline queues are replayed.

use mozhi_core::Error;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::XpReason;

pub struct Award<'a> {
    pub user_id: Uuid,
    pub learning_path_id: Option<Uuid>,
    pub amount: i32,
    pub reason: XpReason,
    pub source_type: &'a str,
    pub source_id: Uuid,
    /// e.g. `"attempt:<uuid>"`. Same key, same award: inserted once.
    pub idempotency_key: String,
}

/// Returns true if the award was newly recorded.
pub async fn award(pool: &PgPool, a: Award<'_>) -> Result<bool, Error> {
    if a.amount == 0 {
        return Ok(false);
    }
    let mut tx = pool.begin().await.map_err(Error::internal)?;
    let inserted = sqlx::query(
        "INSERT INTO xp_transactions
             (user_id, learning_path_id, amount, reason, source_type, source_id, idempotency_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (idempotency_key) DO NOTHING",
    )
    .bind(a.user_id)
    .bind(a.learning_path_id)
    .bind(a.amount)
    .bind(a.reason.as_str())
    .bind(a.source_type)
    .bind(a.source_id)
    .bind(&a.idempotency_key)
    .execute(&mut *tx)
    .await
    .map_err(Error::internal)?
    .rows_affected()
        == 1;

    if inserted {
        // Roll up into the user's local day.
        sqlx::query(
            "INSERT INTO daily_activity (user_id, activity_date, xp_earned)
             SELECT $1, (now() AT TIME ZONE up.timezone)::date, $2
             FROM user_preferences up WHERE up.user_id = $1
             ON CONFLICT (user_id, activity_date)
             DO UPDATE SET xp_earned = daily_activity.xp_earned + EXCLUDED.xp_earned",
        )
        .bind(a.user_id)
        .bind(a.amount)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    }
    tx.commit().await.map_err(Error::internal)?;
    Ok(inserted)
}

#[derive(Debug, Clone, Serialize)]
pub struct XpSummary {
    pub total_xp: i64,
    pub today_xp: i64,
    pub today_active_seconds: i64,
    pub current_streak: i32,
    pub longest_streak: i32,
}

pub async fn summary(pool: &PgPool, user_id: Uuid) -> Result<XpSummary, Error> {
    let (total_xp, today_xp, today_active_seconds, current, longest, last_goal, freezes): (
        i64,
        i64,
        i64,
        i32,
        i32,
        Option<chrono::NaiveDate>,
        i16,
    ) = sqlx::query_as(
        "SELECT
             COALESCE((SELECT sum(amount) FROM xp_transactions WHERE user_id = $1), 0)::bigint,
             COALESCE(td.xp_earned, 0)::bigint,
             COALESCE(td.active_seconds, 0)::bigint,
             s.current_length, s.longest_length, s.last_goal_date, s.freezes_available
         FROM streaks s
         JOIN user_preferences up ON up.user_id = s.user_id
         LEFT JOIN daily_activity td
                ON td.user_id = s.user_id AND td.activity_date = (now() AT TIME ZONE up.timezone)::date
         WHERE s.user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(Error::internal)?
    .ok_or(Error::NotFound("streak"))?;

    let today: chrono::NaiveDate = sqlx::query_scalar(
        "SELECT (now() AT TIME ZONE timezone)::date FROM user_preferences WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await
    .map_err(Error::internal)?;

    let streak = crate::streak::Streak {
        current,
        longest,
        last_goal_date: last_goal,
        freezes_available: freezes,
    };
    Ok(XpSummary {
        total_xp,
        today_xp,
        today_active_seconds,
        current_streak: crate::streak::displayed(streak, today),
        longest_streak: longest,
    })
}
