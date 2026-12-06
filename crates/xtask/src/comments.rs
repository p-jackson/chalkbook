use std::{
    collections::HashMap,
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, bail};
use boundaries::comments::Comment;

use crate::git::git;

type AddedLines = HashMap<PathBuf, Vec<RangeInclusive<usize>>>;

const FIX: &str = "Remove each one. Move anything worth keeping into a name, a test, an ADR, \
                   GLOSSARY.md or the issue. `///` is only for items a library crate exposes \
                   publicly. Only a human adds the `allow-comments` label or passes \
                   `--allow-comments`.";

pub(crate) fn check(root: &Path, base_branch: Option<&str>, allow: bool) -> anyhow::Result<()> {
    let added = added_comments(root, base_branch)?;
    if added.is_empty() {
        eprintln!("no new comments");
        return Ok(());
    }
    let list = added
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n    ");
    if allow {
        eprintln!(
            "{} new comment(s), allowed by --allow-comments:\n    {list}",
            added.len()
        );
        return Ok(());
    }
    bail!(
        "this branch adds {} comment(s):\n    {list}\n{FIX}",
        added.len()
    );
}

fn added_comments(root: &Path, base_branch: Option<&str>) -> anyhow::Result<Vec<Comment>> {
    let base = merge_base(root, base_branch)?;
    let mut added = parse_added_lines(&git(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "--unified=0",
            "--no-color",
            "--no-ext-diff",
            "--find-renames",
            "--diff-filter=d",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            &base,
            "--",
        ],
    )?);
    let untracked = git(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "ls-files",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let whole_file = 1..=usize::MAX;
    for file in untracked.lines() {
        added
            .entry(PathBuf::from(file))
            .or_default()
            .push(whole_file.clone());
    }

    let files: Vec<PathBuf> = added.keys().cloned().collect();
    let comments = boundaries::comments::banned(root, &files)?;
    Ok(comments
        .into_iter()
        .filter(|comment| {
            added.get(&comment.file).is_some_and(|ranges| {
                ranges.iter().any(|range| {
                    *range.start() <= comment.last_line && comment.line <= *range.end()
                })
            })
        })
        .collect())
}

fn merge_base(root: &Path, base_branch: Option<&str>) -> anyhow::Result<String> {
    let branch = base_branch.unwrap_or("main");
    let reference = [format!("origin/{branch}"), branch.to_owned()]
        .into_iter()
        .find(|reference| git(root, &["rev-parse", "--verify", "--quiet", reference]).is_ok())
        .with_context(|| {
            format!(
                "couldn't find `{branch}` or `origin/{branch}` to look for new comments against; \
                 fetch it (in CI, check out with fetch-depth: 0)"
            )
        })?;
    Ok(git(root, &["merge-base", "HEAD", &reference])?
        .trim()
        .to_owned())
}

fn parse_added_lines(diff: &str) -> AddedLines {
    let mut added = AddedLines::new();
    let mut file: Option<PathBuf> = None;
    let mut in_header = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            in_header = true;
            file = None;
        } else if in_header && let Some(path) = line.strip_prefix("+++ ") {
            file = path.strip_prefix("b/").map(PathBuf::from);
        } else if line.starts_with("@@") {
            in_header = false;
            if let Some(file) = &file
                && let Some(range) = new_side(line)
            {
                added.entry(file.clone()).or_default().push(range);
            }
        }
    }
    added
}

fn new_side(hunk_header: &str) -> Option<RangeInclusive<usize>> {
    let new = hunk_header
        .split(' ')
        .find_map(|part| part.strip_prefix('+'))?;
    let (start, count) = match new.split_once(',') {
        Some((start, count)) => (start.parse::<usize>().ok()?, count.parse::<usize>().ok()?),
        None => (new.parse::<usize>().ok()?, 1),
    };
    (count > 0).then(|| start..=start + count - 1)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::git::test_repo;

    fn commit(root: &Path, files: &[(&str, &str)], message: &str) {
        write(root, files);
        git(root, &["add", "."]).unwrap();
        git(root, &["commit", "--quiet", "-m", message]).unwrap();
    }

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (path, text) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    fn found(root: &Path) -> Vec<String> {
        added_comments(root, None)
            .unwrap()
            .iter()
            .map(|comment| format!("{}:{}", comment.file.display(), comment.line))
            .collect()
    }

    const COVERED: [(&str, &str); 6] = [
        ("crates/app/src/main.rs", "fn main() {}\n// new\n"),
        ("e2e/tests/home.spec.ts", "const a = 1;\n// new\n"),
        ("crates/db/migrations/1_users.sql", "SELECT 1;\n-- new\n"),
        ("Cargo.toml", "[workspace]\n# new\n"),
        ("crates/ui/styles.css", "a {}\n/* new */\n"),
        (".github/workflows/check.yml", "on: push\n# new\n"),
    ];

    #[test]
    fn a_comment_added_in_each_covered_language_fails_naming_the_file_and_line() {
        let dir = test_repo();
        let root = dir.path();
        commit(
            root,
            &COVERED.map(|(path, text)| (path, text.lines().next().unwrap())),
            "base",
        );
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        commit(root, &COVERED, "comments");

        let error = check(root, None, false).unwrap_err().to_string();
        for (path, _) in COVERED {
            assert!(error.contains(&format!("{path}:2: ")), "{error}");
        }
        check(root, None, true).unwrap();
    }

    #[test]
    fn comments_already_on_the_base_never_fail() {
        let dir = test_repo();
        let root = dir.path();
        commit(root, &COVERED, "comments on main");
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        commit(
            root,
            &[("Cargo.toml", "[workspace]\n# new\nresolver = \"3\"\n")],
            "edit near a comment",
        );

        check(root, None, false).unwrap();
    }

    #[test]
    fn uncommitted_and_untracked_comments_count() {
        let dir = test_repo();
        let root = dir.path();
        commit(root, &[("Cargo.toml", "[workspace]\n")], "base");
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        write(
            root,
            &[
                ("Cargo.toml", "[workspace]\n# edited\n"),
                ("deny.toml", "# untracked\n"),
            ],
        );

        assert_eq!(found(root), ["Cargo.toml:2", "deny.toml:1"]);
    }

    #[test]
    fn a_moved_file_keeps_its_comments() {
        let dir = test_repo();
        let root = dir.path();
        commit(
            root,
            &[("crates/a/Cargo.toml", "[package]\n# kept\nname = \"a\"\n")],
            "base",
        );
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        git(root, &["mv", "crates/a", "crates/b"]).unwrap();
        git(root, &["commit", "--quiet", "-m", "move"]).unwrap();

        assert_eq!(found(root), Vec::<String>::new());
    }

    #[test]
    fn a_stacked_layer_is_checked_against_the_branch_below_it() {
        let dir = test_repo();
        let root = dir.path();
        commit(root, &[("Cargo.toml", "[workspace]\n")], "base");
        git(root, &["switch", "--quiet", "-c", "lower"]).unwrap();
        commit(root, &[("Cargo.toml", "[workspace]\n# lower\n")], "lower");
        git(root, &["switch", "--quiet", "-c", "upper"]).unwrap();
        commit(root, &[("deny.toml", "# upper\n")], "upper");

        let lines = |base| {
            added_comments(root, base)
                .unwrap()
                .iter()
                .map(|comment| comment.file.display().to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(lines(Some("lower")), ["deny.toml"]);
        assert_eq!(lines(None), ["Cargo.toml", "deny.toml"]);
    }

    #[test]
    fn markdown_and_other_files_are_not_covered() {
        let dir = test_repo();
        let root = dir.path();
        commit(root, &[("README.md", "# Title\n")], "base");
        git(root, &["switch", "--quiet", "-c", "feature"]).unwrap();
        commit(
            root,
            &[
                ("README.md", "# Title\n<!-- note -->\n"),
                ("script.sh", "# note\n"),
                ("e2e/package.json", "{}\n"),
            ],
            "other files",
        );

        assert_eq!(found(root), Vec::<String>::new());
    }

    #[test]
    fn hunk_headers_give_the_added_lines() {
        let diff = "diff --git a/x.rs b/x.rs\n\
                    --- a/x.rs\n\
                    +++ b/x.rs\n\
                    @@ -1,0 +2,3 @@\n\
                    +++ not a header\n\
                    +a\n\
                    +b\n\
                    @@ -9 +12 @@\n\
                    -old\n\
                    +new\n\
                    @@ -20,2 +22,0 @@\n\
                    -gone\n\
                    -gone\n\
                    diff --git a/new.toml b/new.toml\n\
                    new file mode 100644\n\
                    --- /dev/null\n\
                    +++ b/new.toml\n\
                    @@ -0,0 +1 @@\n\
                    +x\n";
        let added = parse_added_lines(diff);
        assert_eq!(added[Path::new("x.rs")], [2..=4, 12..=12]);
        assert_eq!(added[Path::new("new.toml")], [RangeInclusive::new(1, 1)]);
    }
}
