//! Chalkbook's persistence: the migrations in `migrations/` and every sqlx query.
//!
//! Queries are free functions grouped by aggregate (`db::sessions::finish(&mut tx, user, …)`)
//! that take a connection or transaction and return domain types. The caller owns
//! the transaction. Every function touching user data takes the owner's `UserId`
//! and filters on it in SQL. Every function that writes takes a [`WriteTx`], which
//! only [`write_tx`] can open.

use std::{path::Path, time::Duration};

use sqlx::{
    SqliteConnection, Transaction,
    migrate::{MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

// Query functions return domain types. None do yet.
use domain as _;

pub mod health;

/// The connection pool, shared by every request.
pub type Pool = sqlx::SqlitePool;

/// Any error from the database.
pub type Error = sqlx::Error;

/// The migrations in `crates/db/migrations/`, embedded in the binary.
static MIGRATOR: Migrator = sqlx::migrate!();

/// Opens (creating if missing) the SQLite database at `path` with the settings
/// every Chalkbook connection uses.
pub async fn connect(path: &Path) -> Result<Pool, Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5))
        .optimize_on_close(true, None);
    SqlitePoolOptions::new().connect_with(options).await
}

/// Applies every pending migration. Runs at startup, before the server listens.
pub async fn migrate(pool: &Pool) -> Result<(), MigrateError> {
    MIGRATOR.run(pool).await
}

/// A write transaction, opened with `BEGIN IMMEDIATE` so it takes the write lock
/// up front instead of failing with `SQLITE_BUSY_SNAPSHOT` when it first writes.
///
/// Every `db` function that writes takes `&mut WriteTx`. Only `db` can run queries
/// on it, and only [`write_tx`] can open one.
pub struct WriteTx(Transaction<'static, sqlx::Sqlite>);

impl WriteTx {
    /// The connection to run this transaction's queries on.
    #[expect(dead_code, reason = "used by the first db write function")]
    fn conn(&mut self) -> &mut SqliteConnection {
        &mut self.0
    }

    pub async fn commit(self) -> Result<(), Error> {
        self.0.commit().await
    }

    pub async fn rollback(self) -> Result<(), Error> {
        self.0.rollback().await
    }
}

/// Opens a write transaction. This is the only way `web` opens one; read-only
/// paths use the pool or a plain `begin`.
pub async fn write_tx(pool: &Pool) -> Result<WriteTx, Error> {
    pool.begin_with("BEGIN IMMEDIATE").await.map(WriteTx)
}
