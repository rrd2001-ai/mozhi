//! XP rules, streaks and the XP ledger.
//!
//! Rules are deterministic and favour genuine practice: conversation turns
//! earn XP whether or not they contain mistakes, and wrong answers never
//! subtract XP. Speaking should feel safe.

pub mod activity;
pub mod ledger;
pub mod streak;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum XpReason {
    LessonComplete,
    Exercise,
    ConversationTurn,
    ConversationComplete,
    Review,
    Assessment,
    Quest,
    Achievement,
    StreakBonus,
}

impl XpReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LessonComplete => "lesson_complete",
            Self::Exercise => "exercise",
            Self::ConversationTurn => "conversation_turn",
            Self::ConversationComplete => "conversation_complete",
            Self::Review => "review",
            Self::Assessment => "assessment",
            Self::Quest => "quest",
            Self::Achievement => "achievement",
            Self::StreakBonus => "streak_bonus",
        }
    }
}

pub mod rules {
    /// Correct first-try answer.
    pub const EXERCISE_CORRECT: i32 = 2;
    /// Attempted, incorrect: effort still counts a little.
    pub const EXERCISE_ATTEMPTED: i32 = 1;
    pub const LESSON_BASE: i32 = 10;
    /// Bonus for a lesson score of 100%.
    pub const LESSON_PERFECT_BONUS: i32 = 5;
    /// Per substantive learner turn (≥ 2 words) in an AI conversation.
    pub const CONVERSATION_TURN: i32 = 3;
    pub const CONVERSATION_TURN_DAILY_CAP: i32 = 60;
    pub const CONVERSATION_COMPLETE: i32 = 10;
}

pub fn exercise_xp(is_correct: bool) -> i32 {
    if is_correct {
        rules::EXERCISE_CORRECT
    } else {
        rules::EXERCISE_ATTEMPTED
    }
}

pub fn lesson_xp(score: f32) -> i32 {
    rules::LESSON_BASE
        + if score >= 0.999 {
            rules::LESSON_PERFECT_BONUS
        } else {
            0
        }
}

/// XP for one conversation turn, respecting the daily cap that prevents
/// farming XP with one-word messages.
pub fn conversation_turn_xp(learner_text: &str, earned_today_from_turns: i32) -> i32 {
    if learner_text.split_whitespace().count() < 2 {
        return 0;
    }
    let remaining = (rules::CONVERSATION_TURN_DAILY_CAP - earned_today_from_turns).max(0);
    rules::CONVERSATION_TURN.min(remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes_never_cost_xp() {
        assert!(exercise_xp(false) > 0);
    }

    #[test]
    fn turn_xp_is_capped_and_ignores_trivial_turns() {
        assert_eq!(conversation_turn_xp("ok", 0), 0);
        assert_eq!(
            conversation_turn_xp("I want dosa", 0),
            rules::CONVERSATION_TURN
        );
        assert_eq!(
            conversation_turn_xp("I want dosa", rules::CONVERSATION_TURN_DAILY_CAP - 1),
            1
        );
        assert_eq!(
            conversation_turn_xp("I want dosa", rules::CONVERSATION_TURN_DAILY_CAP),
            0
        );
    }

    #[test]
    fn perfect_lesson_bonus() {
        assert_eq!(lesson_xp(1.0), 15);
        assert_eq!(lesson_xp(0.8), 10);
    }
}
