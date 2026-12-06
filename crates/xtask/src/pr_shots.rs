#![expect(
    clippy::print_stdout,
    reason = "the markdown and --attach arguments are this command's output"
)]

use std::{
    fmt::Write as _,
    path::{Path, PathBuf},
};

use anyhow::Context as _;

use crate::git::{git, git_bytes};

const BASELINES: &str = "e2e/tests/__screenshots__";
const MAX_PAIRS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, PartialEq, Eq)]
struct Baseline {
    path: String,
    change: Change,
}

impl Baseline {
    fn name(&self) -> String {
        let relative = self
            .path
            .strip_prefix(BASELINES)
            .unwrap_or(&self.path)
            .trim_start_matches('/');
        relative
            .strip_suffix(".png")
            .unwrap_or(relative)
            .replace(".spec.ts/", "/")
    }

    fn file_stem(&self) -> String {
        self.name().replace('/', "-")
    }
}

pub(crate) fn run(root: &Path, target: &Path, base: &str) -> anyhow::Result<()> {
    let base_ref = [base.to_owned(), format!("origin/{base}")]
        .into_iter()
        .find(|reference| git(root, &["rev-parse", "--verify", "--quiet", reference]).is_ok())
        .with_context(|| format!("couldn't find the base branch `{base}` or `origin/{base}`"))?;
    let merge_base = git(root, &["merge-base", "HEAD", &base_ref])?;
    let merge_base = merge_base.trim();

    let tracked = git(
        root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            merge_base,
            "--",
            BASELINES,
        ],
    )?;
    let untracked = git(
        root,
        &[
            "ls-files",
            "--others",
            "--exclude-standard",
            "--",
            BASELINES,
        ],
    )?;
    let changed = changed_baselines(&tracked, &untracked);

    let out = target.join("pr-shots");
    if out.exists() {
        std::fs::remove_dir_all(&out)
            .with_context(|| format!("couldn't clear {}", out.display()))?;
    }
    std::fs::create_dir_all(&out)?;

    let mut attachments: Vec<PathBuf> = Vec::new();
    for baseline in changed
        .iter()
        .filter(|b| b.change != Change::Deleted)
        .take(MAX_PAIRS)
    {
        let stem = baseline.file_stem();
        if baseline.change == Change::Modified {
            let before = git_bytes(root, &["show", &format!("{merge_base}:{}", baseline.path)])?;
            let path = out.join(format!("{stem}-before.png"));
            std::fs::write(&path, before)?;
            attachments.push(path);
        }
        let path = out.join(format!("{stem}-after.png"));
        std::fs::copy(root.join(&baseline.path), &path)
            .with_context(|| format!("couldn't copy {}", baseline.path))?;
        attachments.push(path);
    }

    let markdown = markdown(&changed, base);
    std::fs::write(out.join("screenshots.md"), &markdown)?;
    println!("{markdown}");
    if !attachments.is_empty() {
        let arguments: Vec<String> = attachments
            .iter()
            .map(|path| {
                let shown = path.strip_prefix(root).unwrap_or(path);
                format!("--attach {}", shown.display())
            })
            .collect();
        println!(
            "<!-- gh pr create/edit arguments -->\n{}",
            arguments.join(" ")
        );
    }
    eprintln!(
        "==> wrote {} file(s) to {}. Reference images as ./<file> in a --body-file \
         inside that directory.",
        attachments.len(),
        out.display()
    );
    Ok(())
}

fn changed_baselines(name_status: &str, untracked: &str) -> Vec<Baseline> {
    let tracked = name_status.lines().filter_map(|line| {
        let (status, path) = line.split_once('\t')?;
        let change = match status.chars().next()? {
            'A' => Change::Added,
            'D' => Change::Deleted,
            _ => Change::Modified,
        };
        Some(Baseline {
            path: path.to_owned(),
            change,
        })
    });
    let untracked = untracked.lines().map(|path| Baseline {
        path: path.to_owned(),
        change: Change::Added,
    });
    let mut changed: Vec<Baseline> = tracked
        .chain(untracked)
        .filter(|baseline| {
            Path::new(&baseline.path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        })
        .collect();
    changed.sort_by(|a, b| a.path.cmp(&b.path));
    changed
}

fn markdown(changed: &[Baseline], base: &str) -> String {
    let (deleted, shown): (Vec<&Baseline>, Vec<&Baseline>) = changed
        .iter()
        .partition(|baseline| baseline.change == Change::Deleted);
    if shown.is_empty() && deleted.is_empty() {
        return format!("No baselines changed since the merge-base with `{base}`.\n");
    }

    let mut parts = vec!["### Baselines changed\n".to_owned()];
    if !shown.is_empty() {
        let mut table = String::from("| Before | After |\n|---|---|\n");
        for baseline in shown.iter().take(MAX_PAIRS) {
            let name = baseline.name();
            let stem = baseline.file_stem();
            let before = if baseline.change == Change::Added {
                "_new_".to_owned()
            } else {
                format!("![{name} before](./{stem}-before.png)")
            };
            let _infallible = writeln!(
                table,
                "| `{name}`<br>{before} | ![{name} after](./{stem}-after.png) |"
            );
        }
        parts.push(table);
    }
    if shown.len() > MAX_PAIRS {
        parts.push(format!(
            "…and {} more, in the Files changed tab: {}.\n",
            shown.len() - MAX_PAIRS,
            names(shown.iter().skip(MAX_PAIRS).copied())
        ));
    }
    if !deleted.is_empty() {
        parts.push(format!("Removed: {}.\n", names(deleted.into_iter())));
    }
    parts.join("\n")
}

fn names<'a>(baselines: impl Iterator<Item = &'a Baseline>) -> String {
    baselines
        .map(|baseline| format!("`{}`", baseline.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baseline(name: &str, change: Change) -> Baseline {
        Baseline {
            path: format!("{BASELINES}/playground.spec.ts/{name}.png"),
            change,
        }
    }

    #[test]
    fn png_baselines_are_picked_from_the_diff_and_the_untracked_files() {
        let name_status = format!(
            "M\t{BASELINES}/playground.spec.ts/stack-default.png\n\
             D\t{BASELINES}/playground.spec.ts/old.png\n\
             M\t{BASELINES}/notes.txt\n"
        );
        let untracked = format!("{BASELINES}/home.spec.ts/home.png\n");

        assert_eq!(
            changed_baselines(&name_status, &untracked),
            [
                Baseline {
                    path: format!("{BASELINES}/home.spec.ts/home.png"),
                    change: Change::Added,
                },
                baseline("old", Change::Deleted),
                baseline("stack-default", Change::Modified),
            ]
        );
    }

    #[test]
    fn names_drop_the_directory_spec_suffix_and_extension() {
        let changed = baseline("stack-default", Change::Modified);
        assert_eq!(changed.name(), "playground/stack-default");
        assert_eq!(changed.file_stem(), "playground-stack-default");
    }

    #[test]
    fn a_modified_baseline_is_a_pair_and_a_new_one_is_after_only() {
        let text = markdown(
            &[
                baseline("row-default", Change::Added),
                baseline("stack-default", Change::Modified),
            ],
            "main",
        );
        assert_eq!(
            text,
            "### Baselines changed\n\n\
             | Before | After |\n|---|---|\n\
             | `playground/row-default`<br>_new_ | ![playground/row-default after](./playground-row-default-after.png) |\n\
             | `playground/stack-default`<br>![playground/stack-default before](./playground-stack-default-before.png) | ![playground/stack-default after](./playground-stack-default-after.png) |\n"
        );
    }

    #[test]
    fn at_most_six_pairs_are_shown_and_the_rest_named() {
        let changed: Vec<Baseline> = (1..=8)
            .map(|n| baseline(&format!("example-{n}"), Change::Modified))
            .collect();
        let text = markdown(&changed, "main");
        assert_eq!(text.matches("-after.png").count(), 6);
        assert!(text.ends_with(
            "…and 2 more, in the Files changed tab: `playground/example-7`, `playground/example-8`.\n"
        ));
    }

    #[test]
    fn removed_baselines_are_listed() {
        let text = markdown(&[baseline("old", Change::Deleted)], "main");
        assert_eq!(
            text,
            "### Baselines changed\n\nRemoved: `playground/old`.\n"
        );
    }

    #[test]
    fn no_change_says_so() {
        assert_eq!(
            markdown(&[], "main"),
            "No baselines changed since the merge-base with `main`.\n"
        );
    }
}
