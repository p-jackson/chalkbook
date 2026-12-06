use std::{
    fmt, io,
    path::{Path, PathBuf},
};

mod css;
mod cursor;
mod exposed;
mod rust;
mod sql;
mod toml;
mod typescript;
mod yaml;

/// A comment that the gate bans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// The file, relative to the workspace root.
    pub file: PathBuf,
    /// The 1-based line the comment starts on.
    pub line: usize,
    /// The 1-based line the comment ends on, the same as `line` for a line comment.
    pub last_line: usize,
    /// The comment's first line, trimmed.
    pub text: String,
}

impl fmt::Display for Comment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file.display(), self.line, self.text)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Rust,
    TypeScript,
    Sql,
    Toml,
    Css,
    Yaml,
}

impl Language {
    fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        match extension {
            "rs" => Some(Self::Rust),
            "ts" | "mts" | "cts" if path.starts_with("e2e") => Some(Self::TypeScript),
            "sql" => Some(Self::Sql),
            "toml" => Some(Self::Toml),
            "css" => Some(Self::Css),
            "yml" | "yaml" => Some(Self::Yaml),
            _ => None,
        }
    }

    fn comments(self, text: &str) -> Vec<cursor::Found> {
        match self {
            Self::Rust => rust::comments(text),
            Self::TypeScript => typescript::comments(text),
            Self::Sql => sql::comments(text),
            Self::Toml => toml::comments(text),
            Self::Css => css::comments(text),
            Self::Yaml => yaml::comments(text),
        }
    }
}

/// Every banned comment in `files`, which are relative to the workspace at
/// `root`, sorted by file and line.
///
/// The covered files are Rust, TypeScript under `e2e/`, SQL, TOML, CSS, and
/// YAML. Others are skipped. Every comment in a covered file is
/// banned except `///` and `/** */` on an item that a library crate under
/// `crates/` exposes publicly: a `pub` item reachable from `src/lib.rs` through
/// `pub` modules or `pub use`, and its `pub` fields, variants, trait items and
/// trait impls.
pub fn banned(root: &Path, files: &[PathBuf]) -> io::Result<Vec<Comment>> {
    let covered: Vec<(&PathBuf, Language)> = files
        .iter()
        .filter_map(|file| Language::of(file).map(|language| (file, language)))
        .collect();
    let exposed_docs = if covered
        .iter()
        .any(|(_, language)| *language == Language::Rust)
    {
        exposed::doc_lines(root)?
    } else {
        exposed::DocLines::new()
    };

    let mut banned = Vec::new();
    for (file, language) in covered {
        let text = std::fs::read_to_string(root.join(file)).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", file.display()))
        })?;
        let lines = LineIndex::new(&text);
        for found in language.comments(&text) {
            let line = lines.line(found.bytes.start);
            if found.outer_doc && exposed_docs.contains(&(file.clone(), line)) {
                continue;
            }
            let body = text.get(found.bytes.clone()).unwrap_or_default();
            banned.push(Comment {
                file: file.clone(),
                line,
                last_line: lines.line(found.bytes.end.saturating_sub(1).max(found.bytes.start)),
                text: body.lines().next().unwrap_or_default().trim().to_owned(),
            });
        }
    }
    banned.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(banned)
}

struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, byte)| *byte == b'\n')
                .map(|(index, _)| index + 1),
        );
        Self { starts }
    }

    fn line(&self, byte: usize) -> usize {
        self.starts.partition_point(|start| *start <= byte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn banned_lines(files: &[(&str, &str)]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let paths: Vec<PathBuf> = files.iter().map(|(path, _)| PathBuf::from(path)).collect();
        banned(dir.path(), &paths)
            .unwrap()
            .iter()
            .map(|comment| format!("{}:{}", comment.file.display(), comment.line))
            .collect()
    }

    const LIB: &str = "crates/a/src/lib.rs";

    #[test]
    fn docs_on_public_items_reachable_from_the_crate_root_pass() {
        let lib = "\
/// a
pub mod shapes;
mod hidden;
/// b
pub use hidden::Reexported;
/// c
pub fn top() {}
";
        let shapes = "\
/// d
pub struct Square {
    /// e
    pub side: u32,
    /// f
    corner: u32,
}
/// g
pub enum Kind {
    /// h
    Flat { /** i */ depth: u32 },
}
/// j
pub trait Area {
    /// k
    fn area(&self) -> u32;
}
/// l
impl Square {
    /// m
    pub fn new() -> Self { todo!() }
    /// n
    fn helper(&self) {}
}
impl Area for Square {
    /// o
    fn area(&self) -> u32 { 0 }
}
/// p
#[component]
pub async fn card(cx: &Cx, /// q
    title: String) {}
";
        let hidden = "\
/// r
pub struct Reexported;
/// s
pub struct NotReexported;
";
        assert_eq!(
            banned_lines(&[
                (LIB, lib),
                ("crates/a/src/shapes.rs", shapes),
                ("crates/a/src/hidden.rs", hidden),
            ]),
            [
                "crates/a/src/hidden.rs:3",
                "crates/a/src/shapes.rs:5",
                "crates/a/src/shapes.rs:22",
            ]
        );
    }

    #[test]
    fn docs_on_private_crate_and_super_items_fail() {
        let lib = "\
/// a
fn private() {}
/// b
pub(crate) fn in_crate() {}
/// c
pub(super) fn in_super() {}
/// d
pub(in crate) fn in_path() {}
mod inner {
    /// e
    pub fn unreachable() {}
}
pub(crate) mod restricted {
    /// f
    pub fn unreachable() {}
}
fn body() {
    /// g
    pub fn nested() {}
}
";
        assert_eq!(
            banned_lines(&[(LIB, lib)]),
            [
                "crates/a/src/lib.rs:1",
                "crates/a/src/lib.rs:3",
                "crates/a/src/lib.rs:5",
                "crates/a/src/lib.rs:7",
                "crates/a/src/lib.rs:10",
                "crates/a/src/lib.rs:14",
                "crates/a/src/lib.rs:18",
            ]
        );
    }

    #[test]
    fn docs_in_tests_and_binaries_fail() {
        let lib = "\
pub mod tests_too;
#[cfg(test)]
mod tests {
    /// a
    pub fn helper() {}
}
";
        let main = "/// b\npub fn main() {}\n";
        let test = "/// c\npub fn helper() {}\n";
        let xtask = "/// d\npub struct Cli;\n";
        assert_eq!(
            banned_lines(&[
                (LIB, lib),
                (
                    "crates/a/src/tests_too.rs",
                    "#[cfg(test)]\n/// e\npub fn f() {}\n"
                ),
                ("crates/a/src/main.rs", main),
                ("crates/a/tests/it.rs", test),
                ("crates/xtask/src/main.rs", xtask),
            ]),
            [
                "crates/a/src/lib.rs:4",
                "crates/a/src/main.rs:1",
                "crates/a/src/tests_too.rs:2",
                "crates/a/tests/it.rs:1",
                "crates/xtask/src/main.rs:1",
            ]
        );
    }

    #[test]
    fn plain_and_inner_comments_fail_even_on_public_items() {
        let lib = "//! a\n// b\npub fn f() {} // c\n/* d */\npub fn g() {}\n";
        assert_eq!(
            banned_lines(&[(LIB, lib)]),
            [
                "crates/a/src/lib.rs:1",
                "crates/a/src/lib.rs:2",
                "crates/a/src/lib.rs:3",
                "crates/a/src/lib.rs:4",
            ]
        );
    }

    #[test]
    fn only_covered_files_are_checked() {
        assert_eq!(
            banned_lines(&[
                ("README.md", "<!-- a -->\n"),
                ("script.sh", "# b\n"),
                ("src/app.ts", "// c\n"),
                ("e2e/a.ts", "// d\n"),
                ("deploy/litestream.yml", "# e\n"),
                (".github/workflows/check.yml", "# f\n"),
                ("config.yaml", "# g\n"),
            ]),
            [
                ".github/workflows/check.yml:1",
                "config.yaml:1",
                "deploy/litestream.yml:1",
                "e2e/a.ts:1",
            ]
        );
    }
}
