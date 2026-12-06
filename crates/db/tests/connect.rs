#![expect(
    clippy::unwrap_used,
    reason = "test helpers outside #[test] fns fail the test by panicking"
)]

use std::time::Duration;

use sqlx::{
    AssertSqlSafe, Connection, SqliteConnection,
    sqlite::{SqliteConnectOptions, SqlitePool},
};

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

    let pool = db::connect(&path, db::IfMissing::Create).await.unwrap();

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
    let pool = db::connect(&dir.path().join("chalkbook.db"), db::IfMissing::Create)
        .await
        .unwrap();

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
    let pool = db::connect(&path, db::IfMissing::Create).await.unwrap();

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
    let pool = db::connect(&dir.path().join("chalkbook.db"), db::IfMissing::Create)
        .await
        .unwrap();

    db::health::ping(&pool).await.unwrap();
}

#[tokio::test]
async fn connect_without_create_refuses_a_missing_file_and_leaves_it_missing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chalkbook.db");

    let error = db::connect(&path, db::IfMissing::Fail).await.unwrap_err();

    assert!(
        error.to_string().contains("there is no database at"),
        "{error}"
    );
    assert!(!path.exists());
}

#[tokio::test]
async fn connect_without_create_opens_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("chalkbook.db");
    let created = db::connect(&path, db::IfMissing::Create).await.unwrap();
    created.close().await;

    let pool = db::connect(&path, db::IfMissing::Fail).await.unwrap();

    db::health::ping(&pool).await.unwrap();
}

/// Runs SQL with no compile-time form: `_sqlx_migrations` is created at
/// runtime, so it isn't in the offline metadata.
async fn execute(pool: &SqlitePool, sql: &'static str) {
    #[expect(
        clippy::disallowed_methods,
        reason = "_sqlx_migrations is created at runtime, so it isn't in the offline metadata"
    )]
    sqlx::query(sql).execute(pool).await.unwrap();
}

#[tokio::test]
async fn migration_state_is_empty_then_current() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("chalkbook.db"), db::IfMissing::Create)
        .await
        .unwrap();

    assert_eq!(
        db::migration_state(&pool).await.unwrap(),
        db::MigrationState::Empty
    );
    db::migrate(&pool).await.unwrap();
    assert_eq!(
        db::migration_state(&pool).await.unwrap(),
        db::MigrationState::Current
    );
}

#[tokio::test]
async fn migration_state_is_pending_when_an_embedded_migration_is_unapplied() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("chalkbook.db"), db::IfMissing::Create)
        .await
        .unwrap();
    db::migrate(&pool).await.unwrap();
    // Pretend the database was last migrated by an older binary: an earlier
    // migration is applied, and every embedded one is still to come.
    execute(
        &pool,
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
         VALUES (1, 'older', TRUE, x'00', 0)",
    )
    .await;
    execute(&pool, "DELETE FROM _sqlx_migrations WHERE version <> 1").await;

    assert_eq!(
        db::migration_state(&pool).await.unwrap(),
        db::MigrationState::Pending
    );
}

#[tokio::test]
async fn copy_into_writes_a_complete_copy_named_for_the_time() {
    let dir = tempfile::tempdir().unwrap();
    let pool = db::connect(&dir.path().join("chalkbook.db"), db::IfMissing::Create)
        .await
        .unwrap();
    db::migrate(&pool).await.unwrap();
    let copies = dir.path().join("copies");
    std::fs::create_dir(&copies).unwrap();
    // 2026-01-05T09:00:00.042Z
    let at = domain::model::Instant::from_unix_millis(1_767_603_600_042);

    let copy = db::copy_into(&pool, &copies, at).await.unwrap();

    assert_eq!(copy, copies.join("20260105T090000.042Z.db"));
    let reopened = db::connect(&copy, db::IfMissing::Fail).await.unwrap();
    assert_eq!(
        db::migration_state(&reopened).await.unwrap(),
        db::MigrationState::Current
    );
    assert!(
        db::copy_into(&pool, &copies, at).await.is_err(),
        "VACUUM INTO overwrote an existing copy"
    );
}
