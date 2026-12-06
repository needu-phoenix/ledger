use super::{
    db,
    error::TransferError,
    model::{IdempotencyKey, NewTransfer, Reversal, Transfer},
};
use crate::app::AppState;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferRequest {
    from_account_id: i64,
    to_account_id: i64,
    amount: i64,
    idempotency_key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReversalRequest {
    idempotency_key: String,
}

pub async fn create_transfer(
    State(state): State<AppState>,
    Json(req): Json<TransferRequest>,
) -> Result<(StatusCode, Json<Transfer>), TransferError> {
    let t = NewTransfer::new(req.from_account_id, req.to_account_id, req.amount)?;
    let key = IdempotencyKey::parse(&req.idempotency_key)?;

    let transfer = db::transfer(&state.pool, &t, &key).await?;

    Ok((StatusCode::CREATED, Json(transfer)))
}

pub async fn create_reversal(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<ReversalRequest>,
) -> Result<(StatusCode, Json<Reversal>), TransferError> {
    let key = IdempotencyKey::parse(&req.idempotency_key)?;

    let reversal = db::reverse(&state.pool, id, &key).await?;

    Ok((StatusCode::CREATED, Json(reversal)))
}
