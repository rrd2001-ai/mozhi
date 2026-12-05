//! Mozhi HTTP API. Exposed as a library so integration tests can build the
//! router against a test database without starting a server.

pub mod error;
pub mod extract;
pub mod rate_limit;
pub mod routes;
pub mod state;

pub use routes::router;
pub use state::AppState;
