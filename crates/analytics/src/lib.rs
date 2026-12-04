//! Product analytics events (Phase 6). Events carry ids and enums only, never
//! message text or audio, so analytics storage holds no private content.

use mozhi_core::{LanguageCode, Skill};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    PathCreated {
        source: LanguageCode,
        target: LanguageCode,
    },
    LessonCompleted {
        target: LanguageCode,
        score: f32,
        seconds: u32,
    },
    ConversationTurn {
        target: LanguageCode,
        corrections: u8,
    },
    ReviewCompleted {
        items: u32,
    },
    SkillMasteryChanged {
        skill: Skill,
        from: f32,
        to: f32,
    },
}
