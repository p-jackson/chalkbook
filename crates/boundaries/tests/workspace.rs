//! Runs every boundaries rule over the real workspace.

use std::path::Path;

#[test]
fn the_workspace_keeps_its_boundaries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let violations = boundaries::check_workspace(&root);
    assert!(
        violations.is_empty(),
        "{} boundary violation(s):\n\n{}\n",
        violations.len(),
        violations
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n\n")
    );
}
