use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use mozhi_core::Error;
use serde_json::json;

/// HTTP wrapper for domain errors. Body shape matches the `Error` schema in
/// docs/api/openapi.yaml: `{"error": {"code": "...", "message": "..."}}`.
pub struct ApiError(pub Error);

impl From<Error> for ApiError {
    fn from(e: Error) -> Self {
        ApiError(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            Error::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Error::NotFound(_) => StatusCode::NOT_FOUND,
            Error::Conflict(_) => StatusCode::CONFLICT,
            Error::Unauthorized => StatusCode::UNAUTHORIZED,
            Error::Forbidden => StatusCode::FORBIDDEN,
            Error::LimitExceeded(_) => StatusCode::TOO_MANY_REQUESTS,
            Error::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Error::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        // Never leak internal error detail to clients.
        let message = match &self.0 {
            Error::Internal(e) => {
                tracing::error!(error = %e, "internal error");
                "internal server error".to_string()
            }
            other => other.to_string(),
        };
        let body = json!({ "error": { "code": self.0.code(), "message": message } });
        (status, Json(body)).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

/// Convert `validator` failures into a domain validation error.
pub fn validate<T: validator::Validate>(v: &T) -> Result<(), ApiError> {
    v.validate()
        .map_err(|e| ApiError(Error::Validation(e.to_string().replace('\n', "; "))))
}
