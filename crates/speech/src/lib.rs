//! Speech interfaces (Phase 4). Adapters for hosted STT/TTS services or
//! local models implement these traits; the conversation engine never calls
//! a vendor directly. Text practice must keep working when these fail.

use async_trait::async_trait;
use mozhi_core::LanguageCode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SpeechError {
    #[error("unsupported audio format: {0}")]
    UnsupportedFormat(String),
    #[error("audio too long")]
    TooLong,
    #[error("provider unavailable: {0}")]
    Unavailable(String),
}

#[derive(Debug, Clone)]
pub struct AudioRequest {
    pub audio: Vec<u8>,
    pub content_type: String,
    /// Expected language. Learners code-switch, so providers should allow
    /// the familiar language as a secondary hint.
    pub language: LanguageCode,
    pub alternate_language: Option<LanguageCode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transcription {
    pub text: String,
    pub detected_language: Option<LanguageCode>,
    /// Provider confidence. Treated as evidence, never as ground truth.
    pub confidence: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct SpeechRequest {
    pub text: String,
    pub language: LanguageCode,
    pub voice: Option<String>,
    /// 0.5–1.5; beginners benefit from slower speech.
    pub rate: f32,
}

#[derive(Debug, Clone)]
pub struct AudioOutput {
    pub audio: Vec<u8>,
    pub content_type: String,
    pub duration_ms: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct PronunciationRequest {
    pub audio: AudioRequest,
    pub reference_text: String,
}

/// Scored on intelligibility, not on similarity to one native accent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PronunciationResult {
    pub intelligibility: f32,
    pub completeness: f32,
    pub fluency: f32,
    pub words: Vec<WordScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WordScore {
    pub word: String,
    pub score: f32,
    pub issue: Option<String>,
}

#[async_trait]
pub trait SpeechRecognizer: Send + Sync {
    async fn transcribe(&self, request: AudioRequest) -> Result<Transcription, SpeechError>;
}

#[async_trait]
pub trait SpeechSynthesizer: Send + Sync {
    async fn synthesize(&self, request: SpeechRequest) -> Result<AudioOutput, SpeechError>;
}

#[async_trait]
pub trait PronunciationAssessor: Send + Sync {
    async fn assess(
        &self,
        request: PronunciationRequest,
    ) -> Result<PronunciationResult, SpeechError>;
}
