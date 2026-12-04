//! Deterministic, explainable learner model.
//!
//! Everything here is a pure function of learner state, so it is unit-tested
//! without a database and every recommendation carries a human-readable
//! reason. Probabilistic knowledge tracing can replace `recommend` later
//! behind the same signature.

pub mod mastery;
pub mod recommend;
pub mod srs;

pub use recommend::{recommend, LearnerSnapshot, Recommendation};
