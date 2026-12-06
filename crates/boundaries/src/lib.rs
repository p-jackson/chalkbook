use std::{
    fmt,
    path::{Path, PathBuf},
};

pub mod comments;
mod files;
mod get_writes;
mod runtime;
mod scan;
mod styling;
mod theme;
mod ui_imports;
mod walk;

/// A rule that no compiler checks.
///
/// `cargo test` runs `tests/workspace.rs`, which checks every file in the
/// workspace with [`check_workspace`] and fails listing each [`Violation`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// In `crates/web` (ADR 0003): `web` composes `ui` components and plain HTML
    /// elements, and never styles anything. No `class` or `style` attribute
    /// (including `:class` bindings and inside `attributes!`), no `class!`, and
    /// no `<style>` or `<script>` element.
    NoStylingInWeb,
    /// In `crates/ui` (ADR 0003): classes use theme tokens only. No raw palette
    /// colours (`text-red-500`, `bg-black/50`) and no arbitrary values
    /// (`bg-[#f00]`, `w-[137px]`). Arbitrary *variants* (`[&>svg]:size-4`,
    /// `data-[state=open]:…`) select elements rather than set values, so they're
    /// fine, and so is `w-(--sidebar-width)`, which reads a CSS variable. Every
    /// string literal in `ui`'s code is checked, inside macros too, but not doc
    /// comments.
    ThemeTokensOnly,
    /// In the whole workspace (ADR 0003, ADR 0004): no `.js` or `.css` files
    /// outside `ui`. CSS lives in `ui`, and browser behaviour is Topcoat's
    /// runtime, with `raw!` for gaps, never a hand-written script.
    AssetsOnlyInUi,
    /// In `crates/web` (ADR 0004): shard and procedure endpoints skip page and
    /// layout guards and take untrusted input. So every `#[shard]` and
    /// `#[procedure]` starts with the auth guard, `require_user(cx)`, as its
    /// first statement, and declares an explicit, stable path
    /// (`#[shard("/shards/…")]`, `#[procedure("/rpc/…")]`), so a page left open
    /// across a deploy still works.
    RuntimeEndpointGuard,
    /// In `crates/ui` (ADR 0003): `ui` uses `domain::model` and nothing else
    /// from `domain`. Computations (e1RM, Backoff, Last Time) are free functions
    /// in other `domain` modules, so components can't compute; pages do, and
    /// pass the results in as props.
    UiImportsOnlyModel,
    /// In `crates/web` and `crates/db` (Auth and sign-up, #14): no GET request
    /// changes state. With `SameSite=Lax` cookies and Topcoat's `OriginPolicy`,
    /// this is the CSRF defence. It has two halves:
    ///
    /// - **`db`:** every function whose SQL writes (`INSERT`, `UPDATE`,
    ///   `DELETE`, `REPLACE`) takes a `WriteTx`, and only `db::write_tx` opens
    ///   one. So a write always goes through `write_tx`.
    /// - **`web`:** no GET handler reaches `write_tx`. GET handlers are
    ///   `#[page]`s serving GET (the default), `#[route]`s serving GET, HEAD or
    ///   `*`, and `#[layout]`s, which wrap GET pages. "Reaches" follows calls
    ///   through `web`'s own functions and components by name, including calls
    ///   inside `view!`. Matching by name can only over-report, never miss a
    ///   call.
    ///
    /// One write is allowed on GET: `extend_login`, which `require_user` calls
    /// to push the requester's own Login forward at most once a day. A forged
    /// request can only make a victim's Login last longer, which gains an
    /// attacker nothing. Calls are not followed into it; anything else reaching
    /// `write_tx` is still reported.
    NoWritesOnGet,
    /// A file the checker couldn't read or parse, so couldn't check.
    Unreadable,
}

impl Rule {
    fn name(self) -> &'static str {
        match self {
            Self::NoStylingInWeb => "no-styling-in-web",
            Self::ThemeTokensOnly => "theme-tokens-only",
            Self::AssetsOnlyInUi => "assets-only-in-ui",
            Self::RuntimeEndpointGuard => "runtime-endpoint-guard",
            Self::UiImportsOnlyModel => "ui-imports-only-model",
            Self::NoWritesOnGet => "no-writes-on-get",
            Self::Unreadable => "unreadable",
        }
    }
}

/// One broken rule, at a place in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The file, relative to the workspace root.
    pub file: PathBuf,
    /// 1-based. 0 when the violation is the file itself.
    pub line: usize,
    pub rule: Rule,
    /// What is wrong.
    pub problem: String,
    /// How to fix it.
    pub fix: &'static str,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if self.line > 0 {
            write!(f, ":{}", self.line)?;
        }
        write!(
            f,
            ": [{}] {}\n    fix: {}",
            self.rule.name(),
            self.problem,
            self.fix
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Crate {
    Web,
    Ui,
    Db,
    Other,
}

impl Crate {
    fn of(path: &Path) -> Self {
        if path.starts_with("crates/web") {
            Self::Web
        } else if path.starts_with("crates/ui") {
            Self::Ui
        } else if path.starts_with("crates/db") {
            Self::Db
        } else {
            Self::Other
        }
    }
}

struct SourceFile {
    path: PathBuf,
    ast: syn::File,
}

/// Checks the whole workspace at `root` and returns every violation.
pub fn check_workspace(root: &Path) -> Vec<Violation> {
    let walked = walk::workspace_files(root);
    let mut violations = walked.errors;
    violations.extend(files::check(&walked.files));

    let mut sources = Vec::new();
    for path in walked.files.iter().filter(|path| has_extension(path, "rs")) {
        match std::fs::read_to_string(root.join(path)) {
            Ok(text) => match parse(path, &text) {
                Ok(source) => sources.push(source),
                Err(violation) => violations.push(violation),
            },
            Err(error) => violations.push(unreadable(path, &error.to_string())),
        }
    }
    violations.extend(check_sources(&sources));
    violations.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    violations
}

fn check_sources(sources: &[SourceFile]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for source in sources {
        match Crate::of(&source.path) {
            Crate::Web => {
                violations.extend(styling::check(source));
                violations.extend(runtime::check(source));
            }
            Crate::Ui => {
                violations.extend(theme::check(source));
                violations.extend(ui_imports::check(source));
            }
            Crate::Db => violations.extend(get_writes::check_db(source)),
            Crate::Other => {}
        }
    }
    let web: Vec<&SourceFile> = sources
        .iter()
        .filter(|source| Crate::of(&source.path) == Crate::Web)
        .collect();
    violations.extend(get_writes::check_web(&web));
    violations
}

fn parse(path: &Path, text: &str) -> Result<SourceFile, Violation> {
    syn::parse_file(text)
        .map(|ast| SourceFile {
            path: path.to_path_buf(),
            ast,
        })
        .map_err(|error| Violation {
            file: path.to_path_buf(),
            line: error.span().start().line,
            rule: Rule::Unreadable,
            problem: format!("couldn't parse this file: {error}"),
            fix: "make the file compile; the boundaries test can't check what it can't parse",
        })
}

fn unreadable(path: &Path, error: &str) -> Violation {
    Violation {
        file: path.to_path_buf(),
        line: 0,
        rule: Rule::Unreadable,
        problem: format!("couldn't read this file: {error}"),
        fix: "check the file's permissions and encoding",
    }
}

fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|found| found == extension)
}

#[cfg(test)]
fn check_snippet(path: &str, text: &str) -> Vec<Violation> {
    let source = parse(Path::new(path), text).unwrap();
    check_sources(&[source])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn violations_print_file_line_rule_and_fix() {
        let violation = Violation {
            file: PathBuf::from("crates/web/src/app.rs"),
            line: 12,
            rule: Rule::NoStylingInWeb,
            problem: "`class` attribute".to_owned(),
            fix: "use a ui component",
        };
        assert_eq!(
            violation.to_string(),
            "crates/web/src/app.rs:12: [no-styling-in-web] `class` attribute\n    fix: use a ui component"
        );
    }

    #[test]
    fn files_outside_the_checked_crates_get_no_rust_rules() {
        let snippet = r#"fn f() { view! { <div class="p-4"></div> } }"#;
        assert_eq!(
            check_snippet("crates/xtask/src/main.rs", snippet),
            Vec::<Violation>::new()
        );
    }

    #[test]
    fn unparsable_files_are_reported() {
        let Err(error) = parse(Path::new("crates/web/src/lib.rs"), "fn {") else {
            panic!("a broken file parsed");
        };
        assert_eq!(error.line, 1);
    }
}
