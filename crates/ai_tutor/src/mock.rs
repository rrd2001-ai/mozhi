//! Deterministic offline tutor. Used in tests, local development without API
//! keys, and as the last-resort fallback so text practice degrades
//! gracefully instead of failing when every provider is down.

use async_trait::async_trait;

use crate::types::*;
use crate::{LanguageModel, TutorError};

#[derive(Debug, Default, Clone)]
pub struct MockTutor;

#[async_trait]
impl LanguageModel for MockTutor {
    fn provider(&self) -> &str {
        "mock"
    }

    fn model(&self) -> &str {
        "mock-tutor-1"
    }

    async fn tutor_turn(&self, req: TutorRequest) -> Result<TutorTurn, TutorError> {
        let words = req.learner_message.split_whitespace().count();
        let mut corrections = Vec::new();
        let mut natural = None;

        // A tiny rule so the mock exercises the correction path end to end.
        if req.learner.target_language == mozhi_core::LanguageCode::En
            && req.learner_message.to_lowercase().starts_with("i want")
        {
            natural = Some(format!("I'd like{}", &req.learner_message[6..]));
            corrections.push(Correction {
                category: ErrorCategory::NaturalExpression,
                severity: Severity::Minor,
                error_code: "en.politeness.want_vs_would_like".into(),
                excerpt: "I want".into(),
                suggestion: "I'd like".into(),
                explanation: format!(
                    "[{}] \"I'd like\" sounds more polite than \"I want\" when ordering.",
                    req.learner.teaching_language
                ),
            });
        }

        Ok(TutorTurn {
            reply: format!("({}) Thanks! Tell me more.", req.learner.target_language),
            understandable: words > 0,
            natural_alternative: natural,
            corrections,
            scores: TurnScores {
                grammar: 0.8,
                vocabulary: 0.8,
                fluency: (words as f32 / 10.0).min(1.0),
                task: 0.5,
            },
            task_completed: false,
        }
        .sanitize(req.learner.band))
    }

    async fn summarize(&self, req: SummaryRequest) -> Result<SessionSummary, TutorError> {
        Ok(SessionSummary {
            summary: format!(
                "[{}] You exchanged {} messages.",
                req.learner.teaching_language,
                req.transcript.len()
            ),
            strengths: vec!["You kept the conversation going.".into()],
            focus_areas: req
                .corrections
                .iter()
                .map(|c| c.error_code.clone())
                .collect(),
            new_vocabulary: vec![],
        })
    }

    async fn explain(&self, req: ExplainRequest) -> Result<String, TutorError> {
        Ok(format!(
            "[{}] {}",
            req.explain_in, req.correction.explanation
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mozhi_core::{Band, LanguageCode};

    #[tokio::test]
    async fn mock_corrects_i_want() {
        let req = TutorRequest {
            learner: LearnerContext {
                source_language: LanguageCode::Ta,
                target_language: LanguageCode::En,
                teaching_language: LanguageCode::Ta,
                band: Band::A1,
                recurring_errors: vec![],
                focus_vocabulary: vec![],
            },
            mode: ConversationMode::RolePlay,
            correction_style: CorrectionStyle::EndOfTurn,
            persona: "friendly".into(),
            scenario: None,
            history: vec![],
            learner_message: "I want one dosa and coffee.".into(),
        };
        let turn = MockTutor.tutor_turn(req).await.unwrap();
        assert_eq!(
            turn.natural_alternative.as_deref(),
            Some("I'd like one dosa and coffee.")
        );
        assert_eq!(turn.corrections.len(), 1);
    }
}
