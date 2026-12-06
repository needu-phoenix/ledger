mod common;

use common::*;

use ledger::transfers::{
    self,
    error::TransferError,
    model::{IdempotencyKey, Reversal},
};
use sqlx::PgPool;

async fn reverse_with_key(pool: &PgPool, t_id: i64, key: &str) -> Result<Reversal, TransferError> {
    let key = IdempotencyKey::parse(key).unwrap();
    transfers::db::reverse(pool, t_id, &key).await
}

async fn reverse(pool: &PgPool, t_id: i64) -> Result<Reversal, TransferError> {
    let key = uuid::Uuid::new_v4().to_string();
    reverse_with_key(pool, t_id, &key).await
}

async fn count_reversals(pool: &PgPool, t_id: i64) -> i64 {
    sqlx::query!(
        r#"
            SELECT COUNT(*) AS "count!"
            FROM transactions
            WHERE reverses_id = $1
        "#,
        t_id
    )
    .fetch_one(pool)
    .await
    .unwrap()
    .count
}

async fn count_rejected_reversals(pool: &PgPool, t_id: i64) -> i64 {
    sqlx::query!(
        r#"
            SELECT COUNT(*) AS "count!"
            FROM rejected_transfers
            WHERE reverses_id = $1
            AND kind = 'reversal'
        "#,
        t_id
    )
    .fetch_one(pool)
    .await
    .unwrap()
    .count
}

#[sqlx::test]
async fn reversal_restores_balances(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();

    assert_eq!(balance(&pool, alice).await, 7_500);
    assert_eq!(balance(&pool, bob).await, 2_500);

    let r = reverse(&pool, t.transaction_id).await.unwrap();

    assert_eq!(balance(&pool, alice).await, 10_000);
    assert_eq!(balance(&pool, bob).await, 0);
    assert_eq!(r.reverses_id, t.transaction_id);
    assert_eq!(r.from_account_id, bob);
    assert_eq!(r.to_account_id, alice);
}

#[sqlx::test]
async fn ledger_sums_to_zero_after_reversal(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();
    reverse(&pool, t.transaction_id).await.unwrap();

    assert_eq!(ledger_balance(&pool).await, 0);
}

#[sqlx::test]
async fn cannot_reverse_a_reversal(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();
    let r = reverse(&pool, t.transaction_id).await.unwrap();

    assert_eq!(r.reverses_id, t.transaction_id);
    assert!(matches!(
        reverse(&pool, r.transaction_id).await,
        Err(TransferError::CannotReverseReversal)
    ));
    assert_eq!(count_reversals(&pool, t.transaction_id).await, 1)
}

#[sqlx::test]
async fn cannot_reverse_twice(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();
    let r = reverse(&pool, t.transaction_id).await.unwrap();
    assert_eq!(r.reverses_id, t.transaction_id);

    assert!(matches!(
        reverse(&pool, t.transaction_id).await,
        Err(TransferError::AlreadyReversed)
    ));

    assert_eq!(count_reversals(&pool, t.transaction_id).await, 1)
}

#[sqlx::test]
async fn reversing_unknown_transaction_is_not_found(pool: PgPool) {
    assert!(matches!(
        reverse(&pool, 12345678_i64).await,
        Err(TransferError::TransactionNotFound)
    ));
}

#[sqlx::test]
async fn reversal_rejected_when_recipient_spent_funds(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let carol = new_account(&pool, "Carol", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();
    send(&pool, bob, carol, 2_000).await.unwrap();

    assert!(matches!(
        reverse(&pool, t.transaction_id).await,
        Err(TransferError::InsufficientFunds)
    ));

    assert_eq!(count_rejected_reversals(&pool, t.transaction_id).await, 1);
    assert_eq!(count_reversals(&pool, t.transaction_id).await, 0);
    assert_eq!(balance(&pool, alice).await, 7_500);
    assert_eq!(balance(&pool, bob).await, 500);
    assert_eq!(balance(&pool, carol).await, 2_000);
}

#[sqlx::test]
async fn retried_reversal_replays(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();

    assert_eq!(balance(&pool, alice).await, 7_500);
    assert_eq!(balance(&pool, bob).await, 2_500);

    let r_1 = reverse_with_key(&pool, t.transaction_id, "k1")
        .await
        .unwrap();
    let r_2 = reverse_with_key(&pool, t.transaction_id, "k1")
        .await
        .unwrap();

    assert_eq!(r_1.transaction_id, r_2.transaction_id);
    assert_eq!(count_reversals(&pool, t.transaction_id).await, 1);
    assert_eq!(hits(&pool, "k1").await, 1);
}

#[sqlx::test]
async fn retried_rejected_reversals_stays_rejected(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let carol = new_account(&pool, "Carol", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();

    let t = send(&pool, alice, bob, 2_500).await.unwrap();
    send(&pool, bob, carol, 2_000).await.unwrap();

    assert!(matches!(
        reverse_with_key(&pool, t.transaction_id, "k1").await,
        Err(TransferError::InsufficientFunds)
    ));

    assert!(matches!(
        reverse_with_key(&pool, t.transaction_id, "k1").await,
        Err(TransferError::InsufficientFunds)
    ));

    assert_eq!(count_rejected_reversals(&pool, t.transaction_id).await, 1);
    assert_eq!(count_reversals(&pool, t.transaction_id).await, 0);
    assert_eq!(hits(&pool, "k1").await, 1);
}

#[sqlx::test]
async fn key_cannot_be_reused_for_a_reversal(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();
    let t = send_with_key(&pool, alice, bob, 2_500, "k1").await.unwrap();

    assert!(matches!(
        reverse_with_key(&pool, t.transaction_id, "k1").await,
        Err(TransferError::KeyReused)
    ))
}

#[sqlx::test]
async fn concurrent_reversals_reverse_once(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();
    let t = send(&pool, alice, bob, 2_500).await.unwrap();

    let mut tasks = tokio::task::JoinSet::new();

    for _ in 0..20 {
        let pool = pool.clone();
        tasks.spawn(async move { reverse(&pool, t.transaction_id).await });
    }

    let mut succeeded = 0;
    let mut already_reversed = 0;

    while let Some(joined) = tasks.join_next().await {
        match joined.unwrap() {
            Ok(_) => succeeded += 1,
            Err(TransferError::AlreadyReversed) => already_reversed += 1,
            Err(e) => panic!("unexpected error: {e:?}"),
        }
    }

    assert_eq!(succeeded, 1);
    assert_eq!(already_reversed, 19);
    assert_eq!(balance(&pool, alice).await, 10_000);
    assert_eq!(balance(&pool, bob).await, 0);
    assert_eq!(ledger_balance(&pool).await, 0);
    assert_eq!(count_total_transactions(&pool).await, 3);
}
