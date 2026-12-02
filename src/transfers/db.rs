use crate::transfers::model::IdempotencyKey;

use super::{
    error::TransferError,
    model::{NewTransfer, Transfer},
};
use sqlx::PgPool;

pub async fn transfer(
    pool: &PgPool,
    t: &NewTransfer,
    key: &IdempotencyKey,
) -> Result<Transfer, TransferError> {
    let mut tx = pool.begin().await?;

    let request = serde_json::json!({
        "from": t.from(),
        "to": t.to(),
        "amount": t.amount()
    });

    let idempotency_key = sqlx::query_scalar!(
        r#"
            INSERT INTO idempotency_keys (key, request)
            VALUES ($1, $2)
            ON CONFLICT (key) DO NOTHING
            RETURNING key
        "#,
        key.as_str(),
        request
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(k) = idempotency_key else {
        let retry_transaction = sqlx::query!(
            r#"
                SELECT request, response_status AS "status!", response_body AS "body!"
                FROM idempotency_keys
                WHERE key = $1
            "#,
            key.as_str()
        )
        .fetch_one(&mut *tx)
        .await?;

        if retry_transaction.request != request {
            return Err(TransferError::KeyReused);
        }

        sqlx::query!(
            r#"
                UPDATE idempotency_keys
                SET hits = hits + 1
                WHERE key = $1
            "#,
            key.as_str()
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        match retry_transaction.status {
            201 => {
                let transfer: Transfer = serde_json::from_value(retry_transaction.body)
                    .map_err(|_| TransferError::Internal("stored transfer could not be read"))?;

                return Ok(transfer);
            }
            422 => return Err(TransferError::InsufficientFunds),
            _ => return Err(TransferError::Internal("unexpected stored result")),
        }
    };

    let accounts = sqlx::query!(
        r#"
            SELECT id, currency, allow_negative 
            FROM accounts
            WHERE id IN ($1, $2)
            ORDER BY id
            FOR UPDATE
        "#,
        t.from(),
        t.to()
    )
    .fetch_all(&mut *tx)
    .await?;

    if accounts.len() != 2 {
        return Err(TransferError::AccountNotFound);
    }

    if accounts[0].currency != accounts[1].currency {
        return Err(TransferError::CurrencyMismatch);
    }

    let sender = accounts
        .iter()
        .find(|a| a.id == t.from())
        .ok_or(TransferError::AccountNotFound)?;

    let sender_balance = sqlx::query!(
        r#"
            SELECT COALESCE(SUM(amount), 0)::BIGINT AS "balance!"
            FROM entries
            WHERE account_id = $1
        "#,
        t.from()
    )
    .fetch_one(&mut *tx)
    .await?;

    if !sender.allow_negative && sender_balance.balance < t.amount() {
        sqlx::query!(
            r#"
                INSERT INTO rejected_transfers (from_account_id, to_account_id, amount, reason, idempotency_key)
                VALUES ($1, $2, $3, 'insufficient_funds', $4)
            "#,
            t.from(),
            t.to(),
            t.amount(),
            k
        )
        .execute(&mut *tx)
        .await?;

        let body = serde_json::json!({
            "error": TransferError::InsufficientFunds.to_string()
        });

        sqlx::query!(
            r#"
                UPDATE idempotency_keys
                SET response_status = 422, response_body = $2
                WHERE key = $1
            "#,
            k,
            body
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;

        return Err(TransferError::InsufficientFunds);
    }

    let transaction = sqlx::query!(
        r#"
            INSERT INTO transactions (kind)
            VALUES ('transfer')
            RETURNING id, created_at
        "#
    )
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query!(
        r#"
            INSERT INTO entries (transaction_id, account_id, amount)
            VALUES
                ($1, $2, $3),
                ($1, $4, $5)
        "#,
        transaction.id,
        t.from(),
        -t.amount(),
        t.to(),
        t.amount()
    )
    .execute(&mut *tx)
    .await?;

    let transfer = Transfer {
        transaction_id: transaction.id,
        from_account_id: t.from(),
        to_account_id: t.to(),
        amount: t.amount(),
        currency: sender.currency.clone(),
        created_at: transaction.created_at,
    };

    let body = serde_json::to_value(&transfer)
        .map_err(|_| TransferError::Internal("transfer could not be stored"))?;

    sqlx::query!(
        r#"
            UPDATE idempotency_keys
            SET response_status = 201, response_body = $2
            WHERE key = $1
        "#,
        k,
        body
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(transfer)
}
