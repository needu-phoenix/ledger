mod common;

use common::*;
use ledger::accounts::{self, error::AccountError, model::PageLimit};
use sqlx::PgPool;

#[sqlx::test]
async fn new_account_has_no_entries(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let entry_page = accounts::db::entries(&pool, alice, None, PageLimit::parse(None).unwrap())
        .await
        .unwrap();

    assert_eq!(entry_page.entries.len(), 0);
    assert_eq!(entry_page.next_before, None)
}

#[sqlx::test]
async fn entries_of_unknow_account_not_found(pool: PgPool) {
    let entry_page = accounts::db::entries(&pool, 999, None, PageLimit::parse(None).unwrap()).await;

    assert!(matches!(entry_page, Err(AccountError::NotFound)))
}

#[sqlx::test]
async fn entries_are_newest_first(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, bob, alice, 1_000).await.unwrap();

    let entry_page = accounts::db::entries(&pool, alice, None, PageLimit::parse(None).unwrap())
        .await
        .unwrap();

    let ids: Vec<i64> = entry_page.entries.iter().map(|e| e.id).collect();

    assert!(
        ids.windows(2).all(|pair| pair[0] > pair[1]),
        "ids not strictly decreasing: {ids:?}"
    )
}

#[sqlx::test]
async fn pages_cover_entry_exactly_once(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, bob, alice, 1_000).await.unwrap();
    send(&pool, gbp, alice, 10_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();

    let page_1 = accounts::db::entries(&pool, alice, None, PageLimit::parse(Some(3)).unwrap())
        .await
        .unwrap();

    let page_2 = accounts::db::entries(
        &pool,
        alice,
        page_1.next_before,
        PageLimit::parse(Some(3)).unwrap(),
    )
    .await
    .unwrap();

    let page_3 = accounts::db::entries(
        &pool,
        alice,
        page_2.next_before,
        PageLimit::parse(Some(3)).unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(page_1.entries.len(), 3);
    assert_eq!(page_2.entries.len(), 3);
    assert_eq!(page_3.entries.len(), 1);
    assert_eq!(page_1.next_before, page_1.entries.last().map(|e| e.id));
    assert_eq!(page_2.next_before, page_2.entries.last().map(|e| e.id));
    assert_eq!(page_3.next_before, None);

    let paged: Vec<i64> = [&page_1, &page_2, &page_3]
        .iter()
        .flat_map(|p| p.entries.iter().map(|e| e.id))
        .collect();

    let all: Vec<i64> = sqlx::query_scalar!(
        "SELECT id FROM entries WHERE account_id = $1 ORDER BY id DESC",
        alice
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    assert_eq!(paged, all);
}

#[sqlx::test]
async fn exact_multiple_has_no_empty_last_page(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    send(&pool, gbp, alice, 10_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();
    send(&pool, bob, alice, 1_000).await.unwrap();
    send(&pool, gbp, alice, 10_000).await.unwrap();
    send(&pool, alice, bob, 2_000).await.unwrap();

    let page_1 = accounts::db::entries(&pool, alice, None, PageLimit::parse(Some(3)).unwrap())
        .await
        .unwrap();

    let page_2 = accounts::db::entries(
        &pool,
        alice,
        page_1.next_before,
        PageLimit::parse(Some(3)).unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(page_2.entries.len(), 3);
    assert_eq!(page_2.next_before, None);
}

#[sqlx::test]
async fn new_entries_do_not_shift_pages(pool: PgPool) {
    let alice = new_account(&pool, "Alice", "GBP").await;
    let bob = new_account(&pool, "Bob", "GBP").await;
    let gbp = settlement(&pool, "GBP").await;

    for _ in 0..5 {
        send(&pool, gbp, alice, 1_000).await.unwrap();
    }

    let original: Vec<i64> = sqlx::query_scalar!(
        "SELECT id FROM entries WHERE account_id = $1 ORDER BY id DESC",
        alice
    )
    .fetch_all(&pool)
    .await
    .unwrap();

    let page_1 = accounts::db::entries(&pool, alice, None, PageLimit::parse(Some(3)).unwrap())
        .await
        .unwrap();

    send(&pool, alice, bob, 500).await.unwrap();
    send(&pool, alice, bob, 500).await.unwrap();

    let page_2 = accounts::db::entries(
        &pool,
        alice,
        page_1.next_before,
        PageLimit::parse(Some(3)).unwrap(),
    )
    .await
    .unwrap();

    let page_1_ids: Vec<i64> = page_1.entries.iter().map(|e| e.id).collect();
    let page_2_ids: Vec<i64> = page_2.entries.iter().map(|e| e.id).collect();

    assert_eq!(page_1_ids, original[..3]);
    assert_eq!(page_2_ids, original[3..]);
    assert_eq!(page_2.next_before, None);
}
