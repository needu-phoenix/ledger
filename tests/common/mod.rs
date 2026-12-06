#![allow(dead_code)]
use ledger::transfers::{
    self,
    error::TransferError,
    model::{NewTransfer, Transfer},
};
use ledger::{
    accounts::{
        self,
        model::{AccountName, Currency},
    },
    transfers::model::IdempotencyKey,
};
use sqlx::PgPool;

pub async fn settlement(pool: &PgPool, currency: &str) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT id FROM accounts WHERE allow_negative AND currency = $1
        "#,
        currency
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn new_account(pool: &PgPool, name: &str, currency: &str) -> i64 {
    let name = AccountName::parse(name).unwrap();
    let currency = Currency::parse(currency).unwrap();
    accounts::db::create(pool, &name, &currency)
        .await
        .unwrap()
        .id
}

pub async fn send_with_key(
    pool: &PgPool,
    from: i64,
    to: i64,
    amount: i64,
    key: &str,
) -> Result<Transfer, TransferError> {
    let t = NewTransfer::new(from, to, amount).unwrap();
    let key = IdempotencyKey::parse(key).unwrap();
    transfers::db::transfer(pool, &t, &key).await
}

pub async fn send(
    pool: &PgPool,
    from: i64,
    to: i64,
    amount: i64,
) -> Result<Transfer, TransferError> {
    let key = uuid::Uuid::new_v4().to_string();
    send_with_key(pool, from, to, amount, &key).await
}

pub async fn balance(pool: &PgPool, id: i64) -> i64 {
    accounts::db::balance(pool, id).await.unwrap().balance
}

pub async fn count_total_transactions(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COUNT(*) as "count!"
            FROM transactions
        "#
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn count_keys(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COUNT(*) AS "count!"
            FROM idempotency_keys
        "#
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn hits(pool: &PgPool, key: &str) -> i32 {
    sqlx::query_scalar!(
        r#"
            SELECT hits
            FROM idempotency_keys
            WHERE key = $1
        "#,
        key
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn count_transaction_id(pool: &PgPool, t_id: i64) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COUNT(*) as "count!"
            FROM entries
            WHERE transaction_id = $1
        "#,
        t_id
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn sum_transaction_id_amount(pool: &PgPool, t_id: i64) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COALESCE(SUM(amount), 0)::BIGINT AS "total!"
            FROM entries
            WHERE transaction_id = $1
        "#,
        t_id
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn ledger_balance(pool: &PgPool) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COALESCE(SUM(amount), 0)::BIGINT AS "total!"
            FROM entries
        "#,
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

pub async fn count_rejected_transfers(pool: &PgPool, key: &str) -> i64 {
    sqlx::query_scalar!(
        r#"
            SELECT COUNT(*) AS "count!"
            FROM rejected_transfers
            WHERE idempotency_key = $1
        "#,
        key
    )
    .fetch_one(pool)
    .await
    .unwrap()
}
