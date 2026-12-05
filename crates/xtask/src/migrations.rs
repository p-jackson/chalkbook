//! A merged migration is never edited (Database schema and migration
//! conventions, #18): production has already applied it, and a changed checksum
//! stops the server at startup. So every migration that exists at the merge-base
//! with `main` must be byte-for-byte the same in the working tree.

use std::{path::Path, process::Command};

use anyhow::{Context as _, bail};

const MIGRATIONS: &str = "crates/db/migrations";

/// Fails if any `.sql` file in `crates/db/migrations/` that exists at the
/// merge-base of `HEAD` and `main` was changed, renamed or deleted, including
/// uncommitted changes.
pub(crate) fn check_unchanged_since_main(root: &Path) -> anyhow::Result<()> {
    let main = ["origin/main", "main"]
        .into_iter()
        .find(|reference| git(root, &["rev-parse", "--verify", "--quiet", reference]).is_ok())
        .context(
            "couldn't find `main` or `origin/main` to compare migrations against; \
             fetch main (in CI, check out with fetch-depth: 0)",
        )?;
    let base = git(root, &["merge-base", "HEAD", main])?;
    let changed = git(
        root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            base.trim(),
            "--",
            MIGRATIONS,
        ],
    )?;
    let edited = edited_migrations(&changed);
    if !edited.is_empty() {
        bail!(
            "these migrations exist on {main} and were changed or deleted:\n    {}\n\
             A merged migration is never edited: revert the change and add a new \
             migration instead (`sqlx migrate add --source {MIGRATIONS} <name>`).",
            edited.join("\n    ")
        );
    }
    Ok(())
}

/// The `.sql` files `git diff --name-status --no-renames` reports as modified or
/// deleted. Added files are new migrations, which is how changes should happen.
fn edited_migrations(name_status: &str) -> Vec<String> {
    name_status
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(status, path)| {
            let is_sql = Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("sql"));
            !status.starts_with('A') && is_sql
        })
        .map(|(_, path)| path.to_owned())
        .collect()
}

fn git(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .context("couldn't run git")?;
    if !output.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(String::from_utf8(output.stdout)?)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// A repository whose `main` has one migration, checked out on a branch.
    fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for args in [
            &["init", "--quiet", "--initial-branch", "main"][..],
            &["config", "user.email", "test@example.test"],
            &["config", "user.name", "Test"],
            &["config", "commit.gpgsign", "false"],
        ] {
            git(root, args).unwrap();
        }
        fs::create_dir_all(root.join(MIGRATIONS)).unwrap();
        fs::write(
            root.join(MIGRATIONS).join("20260101000000_users.sql"),
            "CREATE TABLE users (id INTEGER PRIMARY KEY) STRICT;\n",
        )
        .unwrap();
        git(root, &["add", "."]).unwrap();
        git(root, &["commit", "--quiet", "-m", "users"]).unwrap();
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        dir
    }

    #[test]
    fn new_migrations_are_fine() {
        let dir = repo();
        let root = dir.path();
        fs::write(
            root.join(MIGRATIONS).join("20260201000000_logins.sql"),
            "CREATE TABLE logins (id INTEGER PRIMARY KEY) STRICT;\n",
        )
        .unwrap();
        git(root, &["add", "."]).unwrap();
        git(root, &["commit", "--quiet", "-m", "logins"]).unwrap();

        check_unchanged_since_main(root).unwrap();
    }

    #[test]
    fn editing_a_merged_migration_fails_even_uncommitted() {
        let dir = repo();
        let root = dir.path();
        fs::write(
            root.join(MIGRATIONS).join("20260101000000_users.sql"),
            "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT) STRICT;\n",
        )
        .unwrap();

        let error = check_unchanged_since_main(root).unwrap_err().to_string();
        assert!(error.contains("20260101000000_users.sql"), "{error}");
    }

    #[test]
    fn deleting_or_renaming_a_merged_migration_fails() {
        let dir = repo();
        let root = dir.path();
        git(
            root,
            &[
                "mv",
                &format!("{MIGRATIONS}/20260101000000_users.sql"),
                &format!("{MIGRATIONS}/20260101000001_users.sql"),
            ],
        )
        .unwrap();
        git(root, &["commit", "--quiet", "-m", "rename"]).unwrap();

        let error = check_unchanged_since_main(root).unwrap_err().to_string();
        assert!(error.contains("20260101000000_users.sql"), "{error}");
    }

    #[test]
    fn only_modified_and_deleted_sql_files_count() {
        let name_status = "A\tcrates/db/migrations/2_new.sql\n\
                           M\tcrates/db/migrations/1_old.sql\n\
                           D\tcrates/db/migrations/0_gone.sql\n\
                           M\tcrates/db/migrations/README.md\n";
        assert_eq!(
            edited_migrations(name_status),
            [
                "crates/db/migrations/1_old.sql",
                "crates/db/migrations/0_gone.sql"
            ]
        );
    }
}
