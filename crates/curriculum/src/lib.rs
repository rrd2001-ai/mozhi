//! Concept library, courses, lessons and exercises.
//!
//! Courses are authored once per target language. What a learner reads
//! (titles, explanations, instructions, hints) comes from `*_localizations`
//! in the path's teaching language, and the source-language side of
//! translation exercises is resolved from the concept library. That is how one
//! course per target language serves three source languages.

pub mod course_map;
pub mod grading;
pub mod lessons;

pub use grading::{grade, Grade};
