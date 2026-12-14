use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use domain::model::Instant;
use sqlx::{
    SqliteConnection, Transaction,
    migrate::{Migrate as _, MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

/// Exercises: each user's own list, names unique per user ignoring (ASCII) case
/// and including archived ones.
pub mod exercises;
/// The liveness check behind `/healthz`.
pub mod health;
/// History: Last Time, the Sets Best is worked out from, and each Exercise's
/// past Sessions. Only finished Sessions feed them, and deleted ones never do.
pub mod history;
/// Invites: single-use codes the admin mints, needed to sign up. They belong to
/// no user, so nothing here takes a `UserId`. Only a code's SHA-256 is stored.
pub mod invites;
/// Logins: one per signed-in browser, looked up by the SHA-256 of the token in
/// its cookie. Expiry and extension times come from the caller's `Clock`.
pub mod logins;
/// Planned Exercises: the ordered exercises of a Workout.
pub mod planned_exercises;
/// Planned Sets: the ordered sets of a Planned Exercise.
pub mod planned_sets;
/// Session Exercises: the ordered exercises of a Session. Like everything in
/// a Session, they're invisible once it's deleted.
pub mod session_exercises;
/// Sessions: what each user did in the gym. At most one per user is unfinished,
/// which the database enforces. Deleting one only hides it, and every query
/// here leaves deleted ones out.
pub mod sessions;
/// Sets: the ordered Sets of a Session Exercise, holding what was done beside
/// the targets they were copied with.
pub mod sets;
/// Users: the owner of every other row, created at sign-up and by fixtures.
pub mod users;
/// Workouts: each user's own plans, names unique per user ignoring (ASCII) case
/// and including archived ones.
pub mod workouts;

/// The connection pool, shared by every request.
pub type Pool = sqlx::SqlitePool;

/// Any error from the database.
pub type Error = sqlx::Error;

static MIGRATOR: Migrator = sqlx::migrate!();

const MIGRATIONS_TABLE: &str = "_sqlx_migrations";

/// Whether [`connect`] may create the database file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IfMissing {
    /// Create an empty database. For tests, fixtures, local development and
    /// production's very first deploy.
    Create,
    /// Fail. Production's default: a database that should have been restored
    /// from the replica but wasn't must stop the boot, not start an empty one.
    Fail,
}

/// Opens the SQLite database at `path` with the settings every Chalkbook
/// connection uses, creating it only if `if_missing` says so.
pub async fn connect(path: &Path, if_missing: IfMissing) -> Result<Pool, Error> {
    if if_missing == IfMissing::Fail && !path.try_exists()? {
        return Err(Error::Io(io::Error::new(
            io::ErrorKind::NotFound,
            format!("there is no database at {}", path.display()),
        )));
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(if_missing == IfMissing::Create)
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

/// Where the database stands against the migrations embedded in this binary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MigrationState {
    /// No migration has been applied: a new, empty database.
    Empty,
    /// Every embedded migration has been applied.
    Current,
    /// Some migrations were applied before and at least one is pending: the
    /// data is about to change shape.
    Pending,
}

/// Compares the migrations recorded in the database with the embedded ones.
/// Creates sqlx's bookkeeping table if it's missing, as [`migrate`] would.
pub async fn migration_state(pool: &Pool) -> Result<MigrationState, MigrateError> {
    let mut conn = pool.acquire().await?;
    conn.ensure_migrations_table(MIGRATIONS_TABLE).await?;
    let applied: HashSet<i64> = conn
        .list_applied_migrations(MIGRATIONS_TABLE)
        .await?
        .into_iter()
        .map(|migration| migration.version)
        .collect();
    if applied.is_empty() {
        return Ok(MigrationState::Empty);
    }
    let pending = MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
        .any(|migration| !applied.contains(&migration.version));
    Ok(if pending {
        MigrationState::Pending
    } else {
        MigrationState::Current
    })
}

/// Writes a consistent copy of the whole database into the existing directory
/// `dir` with `VACUUM INTO`, named for `at` in UTC (`20261206T101500.123Z.db`,
/// so names sort by time), and returns its path. Fails if that file exists.
pub async fn copy_into(pool: &Pool, dir: &Path, at: Instant) -> Result<PathBuf, Error> {
    let millis = at.unix_millis();
    let seconds = millis.div_euclid(1000);
    let stamp = sqlx::query_scalar!(
        r#"SELECT strftime('%Y%m%dT%H%M%S', ?, 'unixepoch') AS "stamp!: String""#,
        seconds
    )
    .fetch_one(pool)
    .await?;
    let path = dir.join(format!("{stamp}.{:03}Z.db", millis.rem_euclid(1000)));
    let target = path.to_str().ok_or_else(|| {
        Error::Io(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} isn't valid UTF-8", path.display()),
        ))
    })?;
    sqlx::query!("VACUUM INTO ?", target).execute(pool).await?;
    Ok(path)
}

/// A write transaction, opened with `BEGIN IMMEDIATE` so it takes the write lock
/// up front instead of failing with `SQLITE_BUSY_SNAPSHOT` when it first writes.
///
/// Every `db` function that writes takes `&mut WriteTx`. Only `db` can run queries
/// on it, and only [`write_tx`] can open one.
pub struct WriteTx(Transaction<'static, sqlx::Sqlite>);

impl WriteTx {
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

fn position_sign(direction: domain::workout::Direction) -> i64 {
    match direction {
        domain::workout::Direction::Up => -1,
        domain::workout::Direction::Down => 1,
    }
}
