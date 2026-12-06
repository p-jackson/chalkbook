use std::{
    io,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use domain::model::Instant;
const COPIES_KEPT: usize = 3;
pub(crate) fn dir(database: &Path) -> PathBuf {
    database
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("pre-migrate")
}
pub(crate) async fn copy_if_pending(
    pool: &db::Pool,
    database: &Path,
    now: Instant,
) -> anyhow::Result<Option<PathBuf>> {
    let state = db::migration_state(pool)
        .await
        .context("couldn't read which migrations are applied")?;
    if state != db::MigrationState::Pending {
        return Ok(None);
    }
    let dir = dir(database);
    std::fs::create_dir_all(&dir).with_context(|| format!("couldn't create {}", dir.display()))?;
    let copy = db::copy_into(pool, &dir, now)
        .await
        .with_context(|| format!("couldn't copy the database into {}", dir.display()))?;
    prune(&dir).with_context(|| format!("couldn't delete old copies in {}", dir.display()))?;
    Ok(Some(copy))
}
fn prune(dir: &Path) -> io::Result<()> {
    let mut copies = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "db") {
            copies.push(path);
        }
    }
    copies.sort();
    let old = copies.len().saturating_sub(COPIES_KEPT);
    for path in copies.iter().take(old) {
        std::fs::remove_file(path)?;
        tracing::info!("deleted the old pre-migrate copy {}", path.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const JAN_5_2026_0900_UTC: Instant = Instant::from_unix_millis(1_767_603_600_000);

    async fn migrated(database: &Path) -> db::Pool {
        let pool = db::connect(database, db::IfMissing::Create).await.unwrap();
        db::migrate(&pool).await.unwrap();
        pool
    }
    async fn pretend_an_older_binary_migrated_last(pool: &db::Pool) {
        for sql in [
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES (1, 'older', TRUE, x'00', 0)",
            "DELETE FROM _sqlx_migrations WHERE version <> 1",
        ] {
            #[expect(
                clippy::disallowed_methods,
                reason = "_sqlx_migrations is created at runtime, so it isn't in the offline metadata"
            )]
            sqlx::query(sql).execute(pool).await.unwrap();
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn a_new_database_gets_no_copy() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("chalkbook.db");
        let pool = db::connect(&database, db::IfMissing::Create).await.unwrap();

        assert_eq!(
            copy_if_pending(&pool, &database, JAN_5_2026_0900_UTC)
                .await
                .unwrap(),
            None
        );
        assert!(!dir(&database).exists());
    }

    #[tokio::test]
    async fn an_up_to_date_database_gets_no_copy() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("chalkbook.db");
        let pool = migrated(&database).await;

        assert_eq!(
            copy_if_pending(&pool, &database, JAN_5_2026_0900_UTC)
                .await
                .unwrap(),
            None
        );
        assert!(!dir(&database).exists());
    }

    #[tokio::test]
    async fn pending_migrations_copy_the_database_and_keep_the_newest_three() {
        let temp = tempfile::tempdir().unwrap();
        let database = temp.path().join("chalkbook.db");
        let pool = migrated(&database).await;
        pretend_an_older_binary_migrated_last(&pool).await;
        let copies = dir(&database);
        std::fs::create_dir(&copies).unwrap();
        for older in [
            "20250101T000000.000Z.db",
            "20250201T000000.000Z.db",
            "20250301T000000.000Z.db",
        ] {
            std::fs::write(copies.join(older), b"").unwrap();
        }
        std::fs::write(copies.join("notes.txt"), b"").unwrap();

        let copy = copy_if_pending(&pool, &database, JAN_5_2026_0900_UTC)
            .await
            .unwrap();

        assert_eq!(copy, Some(copies.join("20260105T090000.000Z.db")));
        assert_eq!(
            names(&copies),
            [
                "20250201T000000.000Z.db",
                "20250301T000000.000Z.db",
                "20260105T090000.000Z.db",
                "notes.txt",
            ]
        );
    }

    #[test]
    fn copies_go_next_to_the_database() {
        assert_eq!(
            dir(Path::new("/data/chalkbook.db")),
            Path::new("/data/pre-migrate")
        );
    }
}
