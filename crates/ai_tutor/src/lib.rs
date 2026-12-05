//! The tutor contract shared by the server and the on-device engines.
//!
//! Mozhi does not call any hosted AI provider. The tutor model runs on the
//! learner's device: WebLLM (WebGPU) in the browser, an on-device runtime in
//! the mobile app, or a deterministic rule-based engine when neither is
//! available. The client builds the prompt from the [`LearnerContext`] the
//! server sends, runs the model, and submits a structured [`TutorTurn`].
//!
//! This crate defines that contract and the server-side guards:
//! * [`TutorTurn::validate`] bounds what the server will store;
//! * [`TutorTurn::sanitize`] clamps scores and caps corrections by band.
//!
//! Because the evaluation comes from the client, it is treated as advisory
//! evidence: XP, mastery and progression are decided by deterministic server
//! code, and conversation evidence carries a low weight in the learner model.
//!
//! The prompt and the rule-based engine live with the clients
//! (`web/src/core/tutor/`), versioned by `PROMPT_VERSION` in each turn.

pub mod types;

pub use types::*;
