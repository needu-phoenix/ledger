use super::model::{MAX_NAME_LEN, MAX_PAGE_LIMIT, SUPPORTED_CURRENCIES};
use crate::error;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use thiserror::Error;
use tracing::error;

#[derive(Debug, Error)]
pub enum AccountError {
    #[error("account name must not be empty")]
    EmptyName,

    #[error("account name must be at most {MAX_NAME_LEN} characters")]
    NameTooLong,

    #[error("account not found")]
    NotFound,

    #[error("currency must be 3 letters, got {0:?}")]
    InvalidCurrency(String),

    #[error("currency {0:?} not supported. supported currency: {SUPPORTED_CURRENCIES:?}")]
    UnsupportedCurrency(String),

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("limit must be between 1 and {MAX_PAGE_LIMIT}")]
    InvalidLimit,
}

impl IntoResponse for AccountError {
    fn into_response(self) -> Response {
        match self {
            AccountError::EmptyName
            | AccountError::InvalidCurrency(_)
            | AccountError::InvalidLimit
            | AccountError::NameTooLong
            | AccountError::UnsupportedCurrency(_) => {
                error::json_error(StatusCode::BAD_REQUEST, self.to_string())
            }
            AccountError::NotFound => error::json_error(StatusCode::NOT_FOUND, self.to_string()),
            AccountError::Database(e) => {
                error!(error = %e, "account database error");
                error::json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
            }
        }
    }
}
