//! App composites built from the components: what `web`'s pages are made of.

pub mod password_field;
pub mod text_field;

use crate::examples::Example;

/// Every block's named examples, for `/_playground`.
pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    text_field::EXAMPLES.iter().chain(password_field::EXAMPLES)
}

/// The ids that describe a control: its description's and its error's, space
/// separated, or `None` when it has neither.
fn described_by(ids: [Option<&str>; 2]) -> Option<String> {
    let ids: Vec<&str> = ids.into_iter().flatten().collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}
