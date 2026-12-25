//! One error type for the whole API.
//!
//! Handlers return `Result<T, AppError>`. Axum turns an `AppError` into an
//! HTTP response shaped like `{ "error": { "code": "...", "message": "..." } }`,
//! which is the format described in api-design.md.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// The request itself is wrong (bad input). `code` is a short machine-readable name.
    #[error("{message}")]
    BadRequest { code: &'static str, message: String },

    #[error("You need to sign in")]
    Unauthorized,

    #[error("{0}")]
    NotFound(&'static str),

    /// Signed in, but not allowed to do this.
    #[error("{0}")]
    Forbidden(&'static str),

    #[error("{message}")]
    Conflict { code: &'static str, message: String },

    /// Anything unexpected (database down, bug). Details go to the server log, not the user.
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn bad(code: &'static str, message: impl Into<String>) -> Self {
        Self::BadRequest { code, message: message.into() }
    }
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::Conflict { code, message: message.into() }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        Self::Internal(err.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::BadRequest { code, .. } => (StatusCode::BAD_REQUEST, *code),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            AppError::Forbidden(_) => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            AppError::Conflict { code, .. } => (StatusCode::CONFLICT, *code),
            AppError::Internal(err) => {
                tracing::error!(error = ?err, "internal error");
                (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL")
            }
        };
        let message = match &self {
            AppError::Internal(_) => "Something went wrong on our side".to_string(),
            other => other.to_string(),
        };
        (status, Json(json!({ "error": { "code": code, "message": message } }))).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
