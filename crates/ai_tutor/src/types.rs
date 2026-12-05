use mozhi_core::{Band, Error, LanguageCode};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationMode {
    Free,
    Guided,
    RolePlay,
    GrammarFocus,
    Pronunciation,
    VocabularyChallenge,
}

impl ConversationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Free => "free",
            Self::Guided => "guided",
            Self::RolePlay => "role_play",
            Self::GrammarFocus => "grammar_focus",
            Self::Pronunciation => "pronunciation",
            Self::VocabularyChallenge => "vocabulary_challenge",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "guided" => Self::Guided,
            "role_play" => Self::RolePlay,
            "grammar_focus" => Self::GrammarFocus,
            "pronunciation" => Self::Pronunciation,
            "vocabulary_challenge" => Self::VocabularyChallenge,
            _ => Self::Free,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionStyle {
    /// Correct only major errors immediately.
    Inline,
    /// Feedback after every learner turn (default).
    EndOfTurn,
    /// Collect feedback and show it in the summary only.
    EndOfSession,
}

impl CorrectionStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::EndOfTurn => "end_of_turn",
            Self::EndOfSession => "end_of_session",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "inline" => Self::Inline,
            "end_of_session" => Self::EndOfSession,
            _ => Self::EndOfTurn,
        }
    }
}

/// Everything the on-device tutor needs to know about the learner. Sent to
/// the client, which builds the prompt locally.
#[derive(Debug, Clone, Serialize)]
pub struct LearnerContext {
    pub source_language: LanguageCode,
    pub target_language: LanguageCode,
    pub teaching_language: LanguageCode,
    pub band: Band,
    /// Recurring error codes, most frequent first (max 5).
    pub recurring_errors: Vec<String>,
    /// Recently introduced vocabulary to reuse (target language).
    pub focus_vocabulary: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scenario {
    pub id: uuid::Uuid,
    pub slug: String,
    /// Language-neutral brief: roles, goal, success criteria.
    pub brief: serde_json::Value,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCategory {
    Grammar,
    Vocabulary,
    NaturalExpression,
    Pronunciation,
    Spelling,
    WordOrder,
    Register,
    Comprehension,
}

impl ErrorCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Grammar => "grammar",
            Self::Vocabulary => "vocabulary",
            Self::NaturalExpression => "natural_expression",
            Self::Pronunciation => "pronunciation",
            Self::Spelling => "spelling",
            Self::WordOrder => "word_order",
            Self::Register => "register",
            Self::Comprehension => "comprehension",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Minor,
    Moderate,
    Major,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Minor => "minor",
            Self::Moderate => "moderate",
            Self::Major => "major",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Correction {
    pub category: ErrorCategory,
    pub severity: Severity,
    /// Taxonomy key, e.g. `en.article.missing`. Normalized on the server.
    pub error_code: String,
    pub excerpt: String,
    pub suggestion: String,
    /// Explanation in the teaching language.
    pub explanation: String,
}

/// Structured tutor output for one turn, produced by the on-device engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorTurn {
    /// The tutor's in-conversation reply.
    pub reply: String,
    /// Would a native listener understand the learner's message?
    pub understandable: bool,
    pub natural_alternative: Option<String>,
    pub corrections: Vec<Correction>,
    /// 0–1 sub-scores. Advisory evidence for the learner model, not grades.
    pub scores: TurnScores,
    pub task_completed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnScores {
    pub grammar: f32,
    pub vocabulary: f32,
    pub fluency: f32,
    pub task: f32,
}

/// Which on-device engine produced a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineKind {
    /// WebLLM in the browser (WebGPU).
    Webllm,
    /// Deterministic rule-based fallback (no model).
    Rules,
    /// Native on-device model in the mobile app.
    OnDevice,
}

impl EngineKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webllm => "webllm",
            Self::Rules => "rules",
            Self::OnDevice => "on_device",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineInfo {
    pub kind: EngineKind,
    /// e.g. `Qwen3-1.7B-q4f16_1-MLC`, or `rules-v1`.
    pub model: String,
    pub prompt_version: String,
    pub latency_ms: Option<u32>,
}

pub const MAX_LEARNER_CHARS: usize = 1_000;
pub const MAX_REPLY_CHARS: usize = 2_000;
const MAX_FIELD_CHARS: usize = 600;
const MAX_CORRECTIONS_IN: usize = 10;

fn too_long(s: &str, max: usize) -> bool {
    s.chars().count() > max
}

impl EngineInfo {
    pub fn validate(&self) -> Result<(), Error> {
        let ok = |s: &str| {
            !s.is_empty()
                && s.len() <= 100
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        };
        if !ok(&self.model) || !ok(&self.prompt_version) {
            return Err(Error::Validation(
                "engine.model and engine.prompt_version must be 1-100 chars of [A-Za-z0-9._-]"
                    .into(),
            ));
        }
        Ok(())
    }
}

impl TutorTurn {
    /// Reject oversized or malformed client output. The server never trusts
    /// that the client ran the model honestly; it only bounds what is stored
    /// and how much it can influence progress.
    pub fn validate(&self) -> Result<(), Error> {
        let reply = self.reply.trim();
        if reply.is_empty() || too_long(reply, MAX_REPLY_CHARS) {
            return Err(Error::Validation(format!(
                "turn.reply must be 1-{MAX_REPLY_CHARS} characters"
            )));
        }
        if self
            .natural_alternative
            .as_deref()
            .is_some_and(|s| too_long(s, MAX_LEARNER_CHARS))
        {
            return Err(Error::Validation(
                "turn.natural_alternative too long".into(),
            ));
        }
        if self.corrections.len() > MAX_CORRECTIONS_IN {
            return Err(Error::Validation(format!(
                "at most {MAX_CORRECTIONS_IN} corrections"
            )));
        }
        for c in &self.corrections {
            if [&c.error_code, &c.excerpt, &c.suggestion, &c.explanation]
                .iter()
                .any(|s| too_long(s, MAX_FIELD_CHARS))
            {
                return Err(Error::Validation(format!(
                    "correction fields must be at most {MAX_FIELD_CHARS} characters"
                )));
            }
        }
        Ok(())
    }

    /// Clamp scores and drop corrections that would overwhelm the learner.
    /// Beginners see at most 2 corrections per turn, the most severe first.
    pub fn sanitize(mut self, band: Band) -> Self {
        let clamp = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        self.scores.grammar = clamp(self.scores.grammar);
        self.scores.vocabulary = clamp(self.scores.vocabulary);
        self.scores.fluency = clamp(self.scores.fluency);
        self.scores.task = clamp(self.scores.task);
        self.reply = self.reply.trim().to_string();
        self.natural_alternative = self
            .natural_alternative
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        self.corrections
            .sort_by_key(|c| std::cmp::Reverse(c.severity));
        let max = match band {
            Band::A1 | Band::A2 => 2,
            Band::B1 | Band::B2 => 3,
            Band::C1 | Band::C2 => 5,
        };
        self.corrections.truncate(max);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corr(sev: Severity) -> Correction {
        Correction {
            category: ErrorCategory::Grammar,
            severity: sev,
            error_code: "en.article.missing".into(),
            excerpt: "".into(),
            suggestion: "".into(),
            explanation: "".into(),
        }
    }

    fn turn() -> TutorTurn {
        TutorTurn {
            reply: " Sure! ".into(),
            understandable: true,
            natural_alternative: Some("  ".into()),
            corrections: vec![
                corr(Severity::Minor),
                corr(Severity::Major),
                corr(Severity::Moderate),
            ],
            scores: TurnScores {
                grammar: 1.7,
                vocabulary: f32::NAN,
                fluency: -1.0,
                task: 0.5,
            },
            task_completed: false,
        }
    }

    #[test]
    fn sanitize_limits_beginner_corrections_keeping_most_severe() {
        let t = turn().sanitize(Band::A1);
        assert_eq!(t.corrections.len(), 2);
        assert_eq!(t.corrections[0].severity, Severity::Major);
        assert_eq!(t.scores.grammar, 1.0);
        assert_eq!(t.scores.vocabulary, 0.0);
        assert_eq!(t.scores.fluency, 0.0);
        assert_eq!(t.reply, "Sure!");
        assert_eq!(t.natural_alternative, None);
    }

    #[test]
    fn validate_rejects_empty_and_oversized_output() {
        assert!(turn().validate().is_ok());
        let mut t = turn();
        t.reply = "   ".into();
        assert!(t.validate().is_err());
        let mut t = turn();
        t.corrections[0].explanation = "x".repeat(601);
        assert!(t.validate().is_err());
        let mut t = turn();
        t.corrections = (0..11).map(|_| corr(Severity::Minor)).collect();
        assert!(t.validate().is_err());
    }

    #[test]
    fn engine_info_charset() {
        let mut e = EngineInfo {
            kind: EngineKind::Webllm,
            model: "Qwen3-1.7B-q4f16_1-MLC".into(),
            prompt_version: "tutor-v1".into(),
            latency_ms: Some(900),
        };
        assert!(e.validate().is_ok());
        e.model = "<script>".into();
        assert!(e.validate().is_err());
    }

    #[test]
    fn turn_parses_from_engine_json() {
        let json = r#"{
            "reply": "Sure! One dosa and a coffee. Anything else?",
            "understandable": true,
            "natural_alternative": "I'd like one dosa and a coffee, please.",
            "corrections": [{
                "category": "natural_expression", "severity": "minor",
                "error_code": "en.politeness.want_vs_would_like",
                "excerpt": "I want", "suggestion": "I'd like",
                "explanation": "இந்த சூழலில் \"I'd like\" அதிக மரியாதையாக ஒலிக்கும்."
            }],
            "scores": {"grammar": 0.8, "vocabulary": 0.9, "fluency": 0.7, "task": 1.0},
            "task_completed": false
        }"#;
        let t: TutorTurn = serde_json::from_str(json).unwrap();
        assert_eq!(t.corrections[0].category, ErrorCategory::NaturalExpression);
    }
}
