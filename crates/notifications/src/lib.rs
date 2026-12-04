//! Notification interfaces (Phase 6). Reminders are scheduled by the worker
//! in the user's timezone; delivery goes through a [`PushSender`] adapter.

use async_trait::async_trait;
use mozhi_core::LanguageCode;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub enum NotificationKind {
    DailyReminder,
    StreakAtRisk,
    ReviewsDue { count: u32 },
    AchievementEarned { code: String },
}

#[derive(Debug, Clone)]
pub struct Notification {
    pub device_token: String,
    /// Rendered in the user's interface language.
    pub language: LanguageCode,
    pub kind: NotificationKind,
}

#[async_trait]
pub trait PushSender: Send + Sync {
    async fn send(&self, n: &Notification) -> Result<(), String>;
}
