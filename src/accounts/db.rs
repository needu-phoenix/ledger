use super::{
    error::AccountError,
    model::{Account, AccountName, Balance, Currency, Entry, EntryPage, PageLimit},
};
use sqlx::PgPool;

pub async fn create(
    pool: &PgPool,
    name: &AccountName,
    currency: &Currency,
) -> Result<Account, AccountError> {
    let account = sqlx::query_as!(
        Account,
        r#"
        INSERT INTO accounts (name, currency)
        VALUES ($1, $2)
        RETURNING id, name, currency, allow_negative, created_at
        "#,
        name.as_str(),
        currency.as_str()
    )
    .fetch_one(pool)
    .await?;

    Ok(account)
}

pub async fn balance(pool: &PgPool, id: i64) -> Result<Balance, AccountError> {
    let balance = sqlx::query!(
        r#"
            SELECT a.id AS account_id, a.currency, COALESCE(SUM(e.amount), 0)::BIGINT AS "balance!"
            FROM accounts a 
            LEFT JOIN entries e 
            ON e.account_id = a.id
            WHERE a.id = $1
            GROUP BY a.id, a.currency
        "#,
        id
    )
    .fetch_optional(pool)
    .await?
    .ok_or(AccountError::NotFound)?;

    Ok(Balance {
        account_id: balance.account_id,
        balance: balance.balance,
        currency: balance.currency,
    })
}

pub async fn entries(
    pool: &PgPool,
    account_id: i64,
    before: Option<i64>,
    limit: PageLimit,
) -> Result<EntryPage, AccountError> {
    let exists = sqlx::query_scalar!(
        r#"
            SELECT EXISTS(
                SELECT 1 FROM accounts 
                WHERE id = $1
            ) AS "exists!"
        "#,
        account_id
    )
    .fetch_one(pool)
    .await?;

    if !exists {
        return Err(AccountError::NotFound);
    }

    let mut entries = sqlx::query_as!(
        Entry,
        r#"
            SELECT id, transaction_id, amount, created_at
            FROM entries
            WHERE account_id = $1
            AND ($2::BIGINT IS NULL OR id < $2)
            ORDER BY id DESC
            LIMIT $3
        "#,
        account_id,
        before,
        limit.value() + 1
    )
    .fetch_all(pool)
    .await?;

    let page_size = limit.value() as usize;
    let next_before = if entries.len() > page_size {
        entries.truncate(limit.value() as usize);
        entries.last().map(|e| e.id)
    } else {
        None
    };

    Ok(EntryPage {
        entries,
        next_before,
    })
}
