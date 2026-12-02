use super::{
    db,
    error::TransferError,
    model::{IdempotencyKey, NewTransfer, Transfer},
};
use crate::app::AppState;
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransferRequest {
    from_account_id: i64,
    to_account_id: i64,
    amount: i64,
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
