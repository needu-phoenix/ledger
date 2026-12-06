use crate::error;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use thiserror::Error;
use tracing::error;

#[derive(Error, Debug)]
pub enum TransferError {
    #[error("amount must be a positive whole number of pence")]
    InvalidAmount,

    #[error("from account same as to account")]
    SameAccount,

    #[error("account not found")]
    AccountNotFound,

    #[error("accounts' currencies differ")]
    CurrencyMismatch,

    #[error("insufficient funds")]
    InsufficientFunds,

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("idempotency key must be 1 to 255 characters long")]
    InvalidIdempotencyKey,

    #[error("idempotency key was already used with a different request")]
    KeyReused,

    #[error("server error: {0}")]
    Internal(&'static str),

    #[error("a reversal transaction cannot be reversed")]
    CannotReverseReversal,

    #[error("transaction has been reversed")]
    AlreadyReversed,

    #[error("transaction not found")]
    TransactionNotFound,
}

impl IntoResponse for TransferError {
    fn into_response(self) -> Response {
        match self {
            TransferError::InvalidAmount | TransferError::SameAccount => {
                error::json_error(StatusCode::BAD_REQUEST, self.to_string())
            }
            TransferError::AccountNotFound => {
                error::json_error(StatusCode::NOT_FOUND, self.to_string())
            }
            TransferError::CurrencyMismatch => {
                error::json_error(StatusCode::CONFLICT, self.to_string())
            }
            TransferError::InsufficientFunds => {
                error::json_error(StatusCode::UNPROCESSABLE_ENTITY, self.to_string())
            }
            TransferError::Database(e) => {
                error!(error = %e, "transfer database error");
                error::json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
            }
            TransferError::InvalidIdempotencyKey => {
                error::json_error(StatusCode::BAD_REQUEST, self.to_string())
            }
            TransferError::KeyReused => {
                error::json_error(StatusCode::UNPROCESSABLE_ENTITY, self.to_string())
            }
            TransferError::Internal(e) => {
                error!(error = %e, "transfer server error");
                error::json_error(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
            }
            TransferError::AlreadyReversed => {
                error::json_error(StatusCode::CONFLICT, self.to_string())
            }
            TransferError::CannotReverseReversal => {
                error::json_error(StatusCode::UNPROCESSABLE_ENTITY, self.to_string())
            }
            TransferError::TransactionNotFound => {
                error::json_error(StatusCode::NOT_FOUND, self.to_string())
            }
        }
    }
}
