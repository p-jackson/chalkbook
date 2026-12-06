//! Running git.

use std::{path::Path, process::Command};

use anyhow::{Context as _, bail};

/// Runs git in `root` and returns its stdout as text.
pub(crate) fn git(root: &Path, args: &[&str]) -> anyhow::Result<String> {
    Ok(String::from_utf8(git_bytes(root, args)?)?)
}

/// Runs git in `root` and returns its stdout as bytes, for file contents.
pub(crate) fn git_bytes(root: &Path, args: &[&str]) -> anyhow::Result<Vec<u8>> {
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
    Ok(output.stdout)
}

#[cfg(test)]
pub(crate) fn test_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        &["init", "--quiet", "--initial-branch", "main"][..],
        &["config", "user.email", "test@example.test"],
        &["config", "user.name", "Test"],
        &["config", "commit.gpgsign", "false"],
    ] {
        git(dir.path(), args).unwrap();
    }
    dir
}
