use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),
    #[error("redis error: {0}")]
    Redis(String),
    #[error("not found")]
    NotFound,
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("gone: {0}")]
    Gone(String),
    #[error("unprocessable: {0}")]
    Unprocessable(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("too many requests: {0}")]
    TooManyRequests(String),
}

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: String,
    message: String,
}

impl AppError {
    fn code(&self) -> (&'static str, StatusCode) {
        match self {
            AppError::Db(_) | AppError::Internal(_) => {
                ("INTERNAL_ERROR", StatusCode::INTERNAL_SERVER_ERROR)
            }
            AppError::Redis(_) | AppError::Unavailable(_) => {
                ("SERVICE_UNAVAILABLE", StatusCode::SERVICE_UNAVAILABLE)
            }
            AppError::NotFound => ("NOT_FOUND", StatusCode::NOT_FOUND),
            AppError::Unauthorized(_) => ("UNAUTHORIZED", StatusCode::UNAUTHORIZED),
            AppError::BadRequest(_) => ("BAD_REQUEST", StatusCode::BAD_REQUEST),
            AppError::Conflict(_) => ("CONFLICT", StatusCode::CONFLICT),
            AppError::Gone(_) => ("GONE", StatusCode::GONE),
            AppError::Unprocessable(_) => {
                ("UNPROCESSABLE_ENTITY", StatusCode::UNPROCESSABLE_ENTITY)
            }
            AppError::TooManyRequests(_) => ("RATE_LIMITED", StatusCode::TOO_MANY_REQUESTS),
        }
    }

    /// Message safe to show a client. SQL/Redis/internal details only go to the log.
    fn public_message(&self) -> String {
        match self {
            AppError::Db(_) | AppError::Internal(_) | AppError::Redis(_) => {
                tracing::error!(error = %self, "request failed");
                "terjadi kesalahan pada server".to_string()
            }
            _ => self.to_string(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (code, status) = self.code();
        let body = ErrorBody {
            error: ErrorDetail {
                code: code.into(),
                message: self.public_message(),
            },
        };
        (status, axum::Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn internal_errors_do_not_leak_details() {
        let err = AppError::Internal("password=hunter2 host=db.internal".into());
        assert_eq!(err.public_message(), "terjadi kesalahan pada server");
        assert_eq!(err.code().1, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn client_errors_keep_their_message() {
        let err = AppError::BadRequest("qty_kg harus > 0".into());
        assert!(err.public_message().contains("qty_kg"));
        assert_eq!(
            AppError::TooManyRequests("x".into()).code().1,
            StatusCode::TOO_MANY_REQUESTS
        );
    }
}
