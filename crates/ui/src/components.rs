//! Topcoat UI components, copied in with `topcoat ui add` and edited to suit
//! (`components.toml` records what was installed). Each file says what changed
//! from the registry's copy, if anything did beyond lint attributes.

pub mod alert;
pub mod button;
pub mod field;
pub mod input;
pub mod label;

use crate::examples::Example;

/// Every component's named examples, for `/_playground`.
pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    alert::EXAMPLES
        .iter()
        .chain(button::EXAMPLES)
        .chain(field::EXAMPLES)
        .chain(input::EXAMPLES)
        .chain(label::EXAMPLES)
}
