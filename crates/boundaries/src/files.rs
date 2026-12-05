//! [`Rule::AssetsOnlyInUi`]: no `.js` or `.css` files outside `ui`.
//!
//! CSS lives in `ui` (ADR 0003) and browser behaviour is Topcoat's runtime, with
//! `raw!` for gaps, never a hand-written script (ADR 0004).

use std::path::PathBuf;

use crate::{Rule, Violation};

const SCRIPT_AND_STYLE_EXTENSIONS: [&str; 4] = ["js", "mjs", "cjs", "css"];

pub(crate) fn check(files: &[PathBuf]) -> Vec<Violation> {
    files
        .iter()
        .filter(|path| !path.starts_with("crates/ui"))
        .filter(|path| {
            path.extension().is_some_and(|extension| {
                SCRIPT_AND_STYLE_EXTENSIONS
                    .iter()
                    .any(|banned| extension == *banned)
            })
        })
        .map(|path| Violation {
            file: path.clone(),
            line: 0,
            rule: Rule::AssetsOnlyInUi,
            problem: "a script or stylesheet outside the ui crate".to_owned(),
            fix: "put styling in crates/ui (styles.css or a component's classes); build \
                  browser behaviour with Topcoat's runtime, using raw! for gaps; write e2e \
                  tooling in TypeScript",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_paths(paths: &[&str]) -> Vec<PathBuf> {
        let files: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        check(&files)
            .into_iter()
            .map(|violation| violation.file)
            .collect()
    }

    #[test]
    fn scripts_and_stylesheets_outside_ui_are_reported() {
        assert_eq!(
            check_paths(&[
                "crates/web/src/keypad.js",
                "crates/web/assets/app.css",
                "e2e/eslint.config.mjs",
                "e2e/helper.cjs",
            ]),
            [
                "crates/web/src/keypad.js",
                "crates/web/assets/app.css",
                "e2e/eslint.config.mjs",
                "e2e/helper.cjs",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn ui_may_hold_stylesheets_and_other_files_are_fine() {
        assert_eq!(
            check_paths(&[
                "crates/ui/styles.css",
                "crates/web/src/app.rs",
                "e2e/playwright.config.ts",
                "e2e/tests/home.spec.ts",
                "crates/web/src/notes.json",
            ]),
            Vec::<PathBuf>::new()
        );
    }
}
