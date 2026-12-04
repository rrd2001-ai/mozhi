use thiserror::Error as ThisError;

/// Domain-level error. The API layer maps each variant to an HTTP status and a
/// stable machine-readable `code`; clients switch on the code, never on text.
#[derive(Debug, ThisError)]
pub enum Error {
    #[error("{0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(&'static str),
    #[error("conflict: {0}")]
    Conflict(&'static str),
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden")]
    Forbidden,
    #[error("usage limit reached: {0}")]
    LimitExceeded(&'static str),
    #[error("dependency unavailable: {0}")]
    Unavailable(&'static str),
    #[error(transparent)]
    Internal(Box<dyn std::error::Error + Send + Sync>),
}

impl Error {
    pub fn internal<E: std::error::Error + Send + Sync + 'static>(e: E) -> Self {
        Error::Internal(Box::new(e))
    }

    /// Stable code shared with the OpenAPI contract (`docs/api/openapi.yaml`).
    pub fn code(&self) -> &'static str {
        match self {
            Error::Validation(_) => "validation_failed",
            Error::NotFound(_) => "not_found",
            Error::Conflict(_) => "conflict",
            Error::Unauthorized => "unauthorized",
            Error::Forbidden => "forbidden",
            Error::LimitExceeded(_) => "limit_exceeded",
            Error::Unavailable(_) => "dependency_unavailable",
            Error::Internal(_) => "internal_error",
        }
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
