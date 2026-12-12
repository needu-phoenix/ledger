use crate::{
    accounts::{
        db,
        error::AccountError,
        model::{Account, AccountName, Balance, Currency, EntryPage, PageLimit},
    },
    app::AppState,
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct CreateAccountRequest {
    pub name: String,
    pub currency: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntriesQuery {
    before: Option<i64>,
    limit: Option<i64>,
}

pub async fn create_account(
    State(state): State<AppState>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<(StatusCode, Json<Account>), AccountError> {
    let name = AccountName::parse(&req.name)?;
    let currency = match req.currency.as_deref() {
        Some(c) => Currency::parse(c)?,
        None => Currency::default(),
    };

    let account = db::create(&state.pool, &name, &currency).await?;

    Ok((StatusCode::CREATED, Json(account)))
}

pub async fn get_balance(
    State(s): State<AppState>,
    Path(id): Path<i64>,
) -> Result<(StatusCode, Json<Balance>), AccountError> {
    let balance = db::balance(&s.pool, id).await?;

    Ok((StatusCode::OK, Json(balance)))
}

pub async fn get_entries(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(q): Query<EntriesQuery>,
) -> Result<(StatusCode, Json<EntryPage>), AccountError> {
    let limit = PageLimit::parse(q.limit)?;

    let entry_page = db::entries(&state.pool, id, q.before, limit).await?;

    Ok((StatusCode::OK, Json(entry_page)))
}
