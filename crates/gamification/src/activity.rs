//! Daily activity roll-up and streak updates.
//!
//! Active time is credited by deterministic rules (a completed lesson counts
//! its estimated minutes; a conversation turn counts a fixed amount), not by
//! client-reported timers, so it cannot be inflated by leaving a tab open.
//! When a day's active time first reaches the path's daily goal, the streak
//! advances (see [`crate::streak::on_goal_met`]).

use chrono::NaiveDate;
use mozhi_core::Error;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::streak::{self, Streak};

/// Seconds credited per substantive conversation turn.
pub const SECONDS_PER_TURN: i32 = 45;

#[derive(Debug, Clone, Copy, Default)]
pub struct Activity {
    pub seconds: i32,
    pub lessons_completed: i32,
    pub conversation_turns: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayStatus {
    pub date: NaiveDate,
    pub active_seconds: i32,
    pub goal_seconds: i32,
    pub goal_met: bool,
    /// True when this call is the one that met today's goal.
    pub goal_just_met: bool,
    pub current_streak: i32,
}

pub async fn record(
    pool: &PgPool,
    user_id: Uuid,
    daily_goal_minutes: i16,
    a: Activity,
) -> Result<DayStatus, Error> {
    let goal_seconds = i32::from(daily_goal_minutes) * 60;
    let mut tx = pool.begin().await.map_err(Error::internal)?;

    let (date, active_seconds, was_met): (NaiveDate, i32, bool) = sqlx::query_as(
        "WITH today AS (
             SELECT (now() AT TIME ZONE timezone)::date AS d FROM user_preferences WHERE user_id = $1
         ), prev AS (
             SELECT da.goal_met FROM daily_activity da, today
             WHERE da.user_id = $1 AND da.activity_date = today.d
         )
         INSERT INTO daily_activity (user_id, activity_date, active_seconds, lessons_completed, conversation_turns)
         SELECT $1, today.d, $2, $3, $4 FROM today
         ON CONFLICT (user_id, activity_date) DO UPDATE SET
             active_seconds = daily_activity.active_seconds + EXCLUDED.active_seconds,
             lessons_completed = daily_activity.lessons_completed + EXCLUDED.lessons_completed,
             conversation_turns = daily_activity.conversation_turns + EXCLUDED.conversation_turns
         RETURNING activity_date, active_seconds, COALESCE((SELECT goal_met FROM prev), false)",
    )
    .bind(user_id)
    .bind(a.seconds.max(0))
    .bind(a.lessons_completed.max(0))
    .bind(a.conversation_turns.max(0))
    .fetch_one(&mut *tx)
    .await
    .map_err(Error::internal)?;

    let goal_met = active_seconds >= goal_seconds;
    let goal_just_met = goal_met && !was_met;

    let (current, longest, last, freezes): (i32, i32, Option<NaiveDate>, i16) = sqlx::query_as(
        "SELECT current_length, longest_length, last_goal_date, freezes_available
         FROM streaks WHERE user_id = $1 FOR UPDATE",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(Error::internal)?;
    let mut s = Streak {
        current,
        longest,
        last_goal_date: last,
        freezes_available: freezes,
    };

    if goal_just_met {
        sqlx::query(
            "UPDATE daily_activity SET goal_met = TRUE WHERE user_id = $1 AND activity_date = $2",
        )
        .bind(user_id)
        .bind(date)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
        s = streak::on_goal_met(s, date);
        sqlx::query(
            "UPDATE streaks SET current_length = $2, longest_length = $3, last_goal_date = $4,
                    freezes_available = $5, updated_at = now()
             WHERE user_id = $1",
        )
        .bind(user_id)
        .bind(s.current)
        .bind(s.longest)
        .bind(s.last_goal_date)
        .bind(s.freezes_available)
        .execute(&mut *tx)
        .await
        .map_err(Error::internal)?;
    }
    tx.commit().await.map_err(Error::internal)?;

    Ok(DayStatus {
        date,
        active_seconds,
        goal_seconds,
        goal_met,
        goal_just_met,
        current_streak: streak::displayed(s, date),
    })
}
