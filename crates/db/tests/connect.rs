//! `db::connect`, `db::migrate` and `db::write_tx`.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::time::Duration;

use sqlx::{
    AssertSqlSafe, Connection, SqliteConnection,
    sqlite::{SqliteConnectOptions, SqlitePool},
};

/// Reads a pragma through its table-valued function, whose column is usually
/// named after it (`busy_timeout`'s is `timeout`).
async fn pragma(pool: &SqlitePool, name: &str, column: &str) -> String {
    #[expect(
        clippy::disallowed_methods,
        reason = "PRAGMA reads have no compile-time-checked form"
    )]
    let row: (String,) = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT CAST({column} AS TEXT) FROM pragma_{name}"
    )))
    .fetch_one(pool)
    .await
    .unwrap();
    row.0
}

#[tokio::test]
async fn connect_creates_the_file_with_wal_and_the_connection_settings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chalkbook.db");

    let pool = db::connect(&path).await.unwrap();

    assert!(path.is_file());
    assert_eq!(pragma(&pool, "journal_mode", "journal_mode").await, "wal");
    assert_eq!(
        pragma(&pool, "synchronous", "synchronous").await,
        "1",
        "NORMAL"
    );
    assert_eq!(pragma(&pool, "foreign_keys", "foreign_keys").await, "1");
    assert_eq!(pragma(&pool, "busy_timeout", "timeout").await, "5000");
}

#[tokio::test]
async fn migrate_records_migrations_in_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("chalkbook.db")).await.unwrap();

    db::migrate(&pool).await.unwrap();
    db::migrate(&pool).await.unwrap();

    #[expect(
        clippy::disallowed_methods,
        reason = "_sqlx_migrations is created at runtime, so it isn't in the offline metadata"
    )]
    let tables: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tables.0, 1);
}

#[tokio::test]
async fn write_tx_holds_the_write_lock_from_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chalkbook.db");
    let pool = db::connect(&path).await.unwrap();

    let tx = db::write_tx(&pool).await.unwrap();

    let impatient = SqliteConnectOptions::new()
        .filename(&path)
        .busy_timeout(Duration::ZERO);
    let mut other = SqliteConnection::connect_with(&impatient).await.unwrap();
    let blocked = other.begin_with("BEGIN IMMEDIATE").await.map(drop);
    assert!(
        blocked.is_err(),
        "a second writer got in while a write_tx was open"
    );

    tx.rollback().await.unwrap();
    let after = other.begin_with("BEGIN IMMEDIATE").await.unwrap();
    after.rollback().await.unwrap();
}

#[tokio::test]
async fn ping_answers() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("chalkbook.db")).await.unwrap();

    db::health::ping(&pool).await.unwrap();
}
