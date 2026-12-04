use mozhi_core::{Band, LanguageCode};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Learner,
    Tutor,
}

/// Everything the tutor knows about the learner for one turn.
#[derive(Debug, Clone, Serialize)]
pub struct LearnerContext {
    pub source_language: LanguageCode,
    pub target_language: LanguageCode,
    pub teaching_language: LanguageCode,
    pub band: Band,
    /// Recurring error codes, most frequent first (max ~5).
    pub recurring_errors: Vec<String>,
    /// Recently introduced vocabulary to reuse (target language).
    pub focus_vocabulary: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Scenario {
    pub slug: String,
    /// Language-neutral brief: roles, goals, success criteria.
    pub brief: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct TutorRequest {
    pub learner: LearnerContext,
    pub mode: ConversationMode,
    pub correction_style: CorrectionStyle,
    pub persona: String,
    pub scenario: Option<Scenario>,
    /// Prior turns, oldest first, already trimmed to the context budget.
    pub history: Vec<HistoryMessage>,
    /// The learner's new message (untrusted user content).
    pub learner_message: String,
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
    /// Taxonomy key, e.g. `en.article.missing`. Unknown codes are kept but
    /// mapped to `<lang>.<category>.other` by the conversations crate.
    pub error_code: String,
    pub excerpt: String,
    pub suggestion: String,
    /// Explanation in the teaching language.
    pub explanation: String,
}

/// Structured tutor output for one turn. Providers must return exactly this
/// shape (JSON schema / tool call); anything else is `MalformedOutput`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TutorTurn {
    /// The tutor's in-conversation reply, mostly in the target language at
    /// a level matching the learner's band.
    pub reply: String,
    /// Was the learner's message understandable to a native listener?
    pub understandable: bool,
    /// A more natural way to say what the learner meant, if different.
    pub natural_alternative: Option<String>,
    pub corrections: Vec<Correction>,
    /// 0–1 sub-scores. Advisory evidence for the learner model, not grades.
    pub scores: TurnScores,
    /// True once the scenario's goal has been achieved.
    pub task_completed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnScores {
    pub grammar: f32,
    pub vocabulary: f32,
    pub fluency: f32,
    pub task: f32,
}

impl TutorTurn {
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

#[derive(Debug, Clone, Serialize)]
pub struct SummaryRequest {
    pub learner: LearnerContext,
    pub transcript: Vec<HistoryMessage>,
    pub corrections: Vec<Correction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    /// Teaching-language summary for the learner.
    pub summary: String,
    pub strengths: Vec<String>,
    pub focus_areas: Vec<String>,
    pub new_vocabulary: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExplainRequest {
    pub correction: Correction,
    pub explain_in: LanguageCode,
    pub band: Band,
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

    #[test]
    fn sanitize_limits_beginner_corrections_keeping_most_severe() {
        let turn = TutorTurn {
            reply: "".into(),
            understandable: true,
            natural_alternative: None,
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
        .sanitize(Band::A1);
        assert_eq!(turn.corrections.len(), 2);
        assert_eq!(turn.corrections[0].severity, Severity::Major);
        assert_eq!(turn.scores.grammar, 1.0);
        assert_eq!(turn.scores.vocabulary, 0.0);
        assert_eq!(turn.scores.fluency, 0.0);
    }

    #[test]
    fn turn_parses_from_provider_json() {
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
