//! Shared helpers for the db tests: a fresh, migrated database per test.

use domain::{
    account::Email,
    model::{Instant, UserId},
};
use tempfile::TempDir;

/// 2026-01-05T09:00:00Z, the same "now" as the other test layers.
pub(crate) const NOW: Instant = Instant::from_unix_millis(1_767_603_600_000);

pub(crate) const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// A hash the `password_hash` CHECK accepts. The db layer never checks it.
pub(crate) const PASSWORD_HASH: &str =
    "$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaGhhc2hoYXNoaGFzaA";

/// `NOW` moved by a whole number of days.
pub(crate) fn days_from_now(days: i64) -> Instant {
    Instant::from_unix_millis(NOW.unix_millis() + days * DAY_MILLIS)
}

/// A migrated database in a temporary directory, deleted when dropped.
pub(crate) struct TestDb {
    pub(crate) pool: db::Pool,
    _dir: TempDir,
}

impl TestDb {
    pub(crate) async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pool = db::connect(&dir.path().join("test.db")).await.unwrap();
        db::migrate(&pool).await.unwrap();
        Self { pool, _dir: dir }
    }

    /// Creates a user with `email` and commits.
    pub(crate) async fn user(&self, email: &str) -> UserId {
        let mut tx = db::write_tx(&self.pool).await.unwrap();
        let created = db::users::create(&mut tx, &Email::parse(email).unwrap(), PASSWORD_HASH, NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        match created {
            db::users::NewUser::Created(user) => user,
            db::users::NewUser::EmailTaken => panic!("{email} is taken"),
        }
    }
}

impl TestDb {
    /// Deletes `user` the way `chalkbook user delete` will (#30): one
    /// `DELETE`, relying on the schema's cascades.
    pub(crate) async fn delete_user(&self, user: UserId) {
        #[expect(
            clippy::disallowed_methods,
            reason = "there's no db function for deleting users until #30"
        )]
        sqlx::query("DELETE FROM users WHERE id = ?")
            .bind(user.get())
            .execute(&self.pool)
            .await
            .unwrap();
    }
}
