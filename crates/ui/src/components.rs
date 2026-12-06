/// A notice within the page. Unlike Topcoat UI's registry copy, it has no icon
/// column: that grid sized it with arbitrary values (`grid-cols-[0_1fr]`), which
/// the theme rules forbid.
pub mod alert;
pub mod button;
/// A form control with its label, description and error. Trimmed from the
/// registry's copy to the parts Chalkbook uses: no `field_set`, `field_legend`,
/// `field_group`, `field_content`, `field_title` or `field_separator`, and only
/// the vertical orientation.
pub mod field;
/// A text input sized for the phone: taller than Topcoat UI's registry copy,
/// with 16px text, since anything smaller makes iOS Safari zoom in on focus.
pub mod input;
pub mod label;

use crate::examples::Example;

pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    alert::EXAMPLES
        .iter()
        .chain(button::EXAMPLES)
        .chain(field::EXAMPLES)
        .chain(input::EXAMPLES)
        .chain(label::EXAMPLES)
}
