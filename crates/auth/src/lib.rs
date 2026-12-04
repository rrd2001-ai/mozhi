//! Authentication primitives.
//!
//! * Passwords: Argon2id (PHC string format, per-hash random salt).
//! * Access tokens: short-lived HS256 JWTs carrying only the user id.
//! * Refresh tokens: opaque random strings, stored as SHA-256 hashes, rotated
//!   on every use. Re-use of a rotated token revokes the whole token family.

pub mod password;
pub mod refresh;
pub mod tokens;

pub use tokens::{AccessClaims, TokenIssuer};
