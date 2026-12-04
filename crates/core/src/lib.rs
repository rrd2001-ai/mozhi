//! Shared domain primitives used by every Mozhi crate.
//!
//! This crate has no I/O and no framework dependencies. Database rows map to
//! these types through `TryFrom`/`FromStr`, and HTTP errors are produced from
//! [`Error`] in the API app.

pub mod error;
pub mod language;
pub mod proficiency;

pub use error::{Error, Result};
pub use language::{Direction, LanguageCode};
pub use proficiency::{Band, Skill};
