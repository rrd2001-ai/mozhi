use std::collections::HashMap;

use mozhi_core::{Band, Skill};
use serde::Serialize;

/// Thresholds are named so they can be tuned (and later A/B tested) in one place.
pub mod thresholds {
    pub const VOCAB_MASTERY: f32 = 0.6;
    pub const RECURRING_ERROR_COUNT: i32 = 3;
    pub const SPEAKING_CONFIDENCE: f32 = 0.5;
    pub const LISTENING_MASTERY: f32 = 0.55;
    pub const DUE_REVIEWS: i64 = 15;
    /// Minimum evidence before a low score is trusted.
    pub const MIN_EVIDENCE: i32 = 5;
    /// Mean mastery needed (with evidence) to move up a band.
    pub const ADVANCE_MASTERY: f32 = 0.8;
}

#[derive(Debug, Clone)]
pub struct SkillState {
    pub mastery: f32,
    pub confidence: f32,
    pub evidence: i32,
}

#[derive(Debug, Clone)]
pub struct RecurringError {
    pub error_code: String,
    pub category: String,
    pub recent_occurrences: i32,
}

#[derive(Debug, Clone)]
pub struct LearnerSnapshot {
    pub band: Band,
    pub skills: HashMap<Skill, SkillState>,
    pub recurring_errors: Vec<RecurringError>,
    pub due_reviews: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "activity", rename_all = "snake_case")]
pub enum Recommendation {
    VocabularyReview { reason: String },
    GrammarLesson { error_code: String, reason: String },
    GuidedConversation { reason: String },
    ListeningPractice { reason: String },
    ContinuePath { reason: String },
    AdvanceBand { to: Band, reason: String },
}

impl LearnerSnapshot {
    fn skill(&self, s: Skill) -> SkillState {
        self.skills.get(&s).cloned().unwrap_or(SkillState {
            mastery: 0.0,
            confidence: 0.0,
            evidence: 0,
        })
    }

    /// Low *and* backed by enough evidence. New learners are not flagged as weak.
    fn weak(&self, s: Skill, threshold: f32) -> bool {
        let st = self.skill(s);
        st.evidence >= thresholds::MIN_EVIDENCE && st.mastery < threshold
    }
}

/// The rules from PRD §14.2, in priority order.
pub fn recommend(s: &LearnerSnapshot) -> Recommendation {
    use thresholds::*;

    if s.due_reviews >= DUE_REVIEWS || s.weak(Skill::Vocabulary, VOCAB_MASTERY) {
        return Recommendation::VocabularyReview {
            reason: if s.due_reviews >= DUE_REVIEWS {
                format!("{} words are due for review", s.due_reviews)
            } else {
                "vocabulary recall is below target".into()
            },
        };
    }

    if let Some(err) = s
        .recurring_errors
        .iter()
        .filter(|e| e.category == "grammar" && e.recent_occurrences >= RECURRING_ERROR_COUNT)
        .max_by_key(|e| e.recent_occurrences)
    {
        return Recommendation::GrammarLesson {
            error_code: err.error_code.clone(),
            reason: format!(
                "'{}' has recurred {} times recently",
                err.error_code, err.recent_occurrences
            ),
        };
    }

    let speaking = s.skill(Skill::Speaking);
    if speaking.evidence >= MIN_EVIDENCE && speaking.confidence < SPEAKING_CONFIDENCE {
        return Recommendation::GuidedConversation {
            reason: "more speaking practice will build confidence".into(),
        };
    }

    if s.weak(Skill::Listening, LISTENING_MASTERY) {
        return Recommendation::ListeningPractice {
            reason: "listening accuracy is below target".into(),
        };
    }

    if let Some(next) = next_band(s) {
        return Recommendation::AdvanceBand {
            to: next,
            reason: "consistent performance across core skills".into(),
        };
    }

    Recommendation::ContinuePath {
        reason: "no weak areas detected".into(),
    }
}

/// Advance only on demonstrated ability: every core skill must have evidence
/// and the mean must clear the bar.
fn next_band(s: &LearnerSnapshot) -> Option<Band> {
    let core = [
        Skill::Vocabulary,
        Skill::Grammar,
        Skill::Reading,
        Skill::Listening,
    ];
    let states: Vec<SkillState> = core.iter().map(|k| s.skill(*k)).collect();
    if states
        .iter()
        .any(|st| st.evidence < thresholds::MIN_EVIDENCE * 4)
    {
        return None;
    }
    let mean = states.iter().map(|st| st.mastery).sum::<f32>() / states.len() as f32;
    if mean < thresholds::ADVANCE_MASTERY {
        return None;
    }
    let idx = Band::ALL.iter().position(|b| *b == s.band)?;
    Band::ALL.get(idx + 1).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> LearnerSnapshot {
        LearnerSnapshot {
            band: Band::A1,
            skills: Skill::ALL
                .iter()
                .map(|s| {
                    (
                        *s,
                        SkillState {
                            mastery: 0.7,
                            confidence: 0.7,
                            evidence: 10,
                        },
                    )
                })
                .collect(),
            recurring_errors: vec![],
            due_reviews: 0,
        }
    }

    #[test]
    fn due_reviews_come_first() {
        let mut s = snapshot();
        s.due_reviews = 20;
        s.recurring_errors.push(RecurringError {
            error_code: "en.article.missing".into(),
            category: "grammar".into(),
            recent_occurrences: 9,
        });
        assert!(matches!(
            recommend(&s),
            Recommendation::VocabularyReview { .. }
        ));
    }

    #[test]
    fn recurring_grammar_error_triggers_lesson() {
        let mut s = snapshot();
        s.recurring_errors.push(RecurringError {
            error_code: "en.article.missing".into(),
            category: "grammar".into(),
            recent_occurrences: 4,
        });
        assert_eq!(
            recommend(&s),
            Recommendation::GrammarLesson {
                error_code: "en.article.missing".into(),
                reason: "'en.article.missing' has recurred 4 times recently".into()
            }
        );
    }

    #[test]
    fn new_learner_is_not_flagged_weak() {
        let mut s = snapshot();
        for st in s.skills.values_mut() {
            *st = SkillState {
                mastery: 0.0,
                confidence: 0.0,
                evidence: 0,
            };
        }
        assert!(matches!(recommend(&s), Recommendation::ContinuePath { .. }));
    }

    #[test]
    fn low_speaking_confidence_suggests_conversation() {
        let mut s = snapshot();
        s.skills.insert(
            Skill::Speaking,
            SkillState {
                mastery: 0.6,
                confidence: 0.3,
                evidence: 8,
            },
        );
        assert!(matches!(
            recommend(&s),
            Recommendation::GuidedConversation { .. }
        ));
    }

    #[test]
    fn advancement_requires_evidence_and_mastery() {
        let mut s = snapshot();
        assert!(matches!(recommend(&s), Recommendation::ContinuePath { .. }));
        for st in s.skills.values_mut() {
            *st = SkillState {
                mastery: 0.9,
                confidence: 0.9,
                evidence: 40,
            };
        }
        assert!(matches!(
            recommend(&s),
            Recommendation::AdvanceBand { to: Band::A2, .. }
        ));
        s.band = Band::C2;
        assert!(matches!(recommend(&s), Recommendation::ContinuePath { .. }));
    }
}
