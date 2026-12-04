//! Provider-independent AI tutor.
//!
//! The rest of the system talks to [`LanguageModel`], never to a vendor SDK.
//! Adapters (hosted APIs, a local Ollama model, the deterministic
//! [`mock::MockTutor`]) implement it. The tutor returns *structured* output
//! ([`TutorTurn`]); free text from a model is never trusted as a score.
//!
//! Logical components from the PRD map here as follows:
//! * Conversation Tutor, Grammar Evaluator, Translation: one structured call
//!   per turn ([`LanguageModel::tutor_turn`]) with a strict JSON schema.
//! * Session summary: [`LanguageModel::summarize`], run by the worker.
//! * Scoring, XP, progression: NOT here. Deterministic crates own those.

pub mod mock;
pub mod prompt;
pub mod types;

use async_trait::async_trait;
use thiserror::Error;

pub use types::*;

#[derive(Debug, Error)]
pub enum TutorError {
    #[error("provider timed out")]
    Timeout,
    #[error("provider rate limited")]
    RateLimited,
    #[error("provider unavailable: {0}")]
    Unavailable(String),
    #[error("provider returned malformed output: {0}")]
    MalformedOutput(String),
    #[error("request rejected by safety policy")]
    Refused,
}

#[async_trait]
pub trait LanguageModel: Send + Sync {
    /// Short identifier for metering and `message_feedback.model_provider`.
    fn provider(&self) -> &str;
    fn model(&self) -> &str;

    /// Produce the tutor's reply to the learner's latest message, together
    /// with a structured evaluation of that message.
    async fn tutor_turn(&self, request: TutorRequest) -> Result<TutorTurn, TutorError>;

    /// Summarize a finished session for the learner and the learner model.
    async fn summarize(&self, request: SummaryRequest) -> Result<SessionSummary, TutorError>;

    /// Explain a correction again in a chosen language ("explain in Tamil").
    async fn explain(&self, request: ExplainRequest) -> Result<String, TutorError>;
}
