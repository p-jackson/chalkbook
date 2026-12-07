/// What a list or page shows before there's anything in it.
pub mod empty_state;
/// A list of links, such as a user's Exercises.
pub mod link_list;
/// A labelled password input with a Show/Hide toggle.
pub mod password_field;
/// A labelled text input with an optional description and error.
pub mod text_field;

use crate::examples::Example;

pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    text_field::EXAMPLES
        .iter()
        .chain(password_field::EXAMPLES)
        .chain(empty_state::EXAMPLES)
        .chain(link_list::EXAMPLES)
}

fn described_by(ids: [Option<&str>; 2]) -> Option<String> {
    let ids: Vec<&str> = ids.into_iter().flatten().collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}
