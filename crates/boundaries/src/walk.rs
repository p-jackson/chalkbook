//! Finding the workspace's files.

use std::path::{Path, PathBuf};

use crate::{Rule, Violation};

pub(crate) struct Walked {
    /// Every file that isn't ignored, relative to the root.
    pub(crate) files: Vec<PathBuf>,
    pub(crate) errors: Vec<Violation>,
}

/// Every file under `root` that `.gitignore` doesn't exclude, hidden ones
/// included, so build output, `node_modules` and agent worktrees are skipped.
pub(crate) fn workspace_files(root: &Path) -> Walked {
    let mut walked = Walked {
        files: Vec::new(),
        errors: Vec::new(),
    };
    let entries = ignore::WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| entry.file_name() != ".git")
        .build();
    for entry in entries {
        match entry {
            Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                if let Ok(relative) = entry.path().strip_prefix(root) {
                    walked.files.push(relative.to_path_buf());
                }
            }
            Ok(_) => {}
            Err(error) => walked.errors.push(Violation {
                file: PathBuf::new(),
                line: 0,
                rule: Rule::Unreadable,
                problem: format!("couldn't list the workspace: {error}"),
                fix: "check the permissions of the reported path",
            }),
        }
    }
    walked.files.sort();
    walked
}
