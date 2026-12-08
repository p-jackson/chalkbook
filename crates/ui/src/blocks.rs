/// A list row that picks something.
pub mod choice_row;
/// A list row in Edit mode.
pub mod edit_row;
/// What a list or page shows before there's anything in it.
pub mod empty_state;
/// A list of rows, most often links, such as a user's Exercises.
pub mod link_list;
/// A grid of buttons where one is the current choice.
pub mod option_grid;
/// A labelled password input with a Show/Hide toggle.
pub mod password_field;
/// A search box for a list.
pub mod search_form;
/// A small number changed one at a time.
pub mod stepper;
/// A labelled text input with an optional description and error.
pub mod text_field;

use crate::examples::Example;

pub(crate) fn examples() -> impl Iterator<Item = &'static Example> {
    text_field::EXAMPLES
        .iter()
        .chain(password_field::EXAMPLES)
        .chain(empty_state::EXAMPLES)
        .chain(link_list::EXAMPLES)
        .chain(choice_row::EXAMPLES)
        .chain(edit_row::EXAMPLES)
        .chain(option_grid::EXAMPLES)
        .chain(stepper::EXAMPLES)
        .chain(search_form::EXAMPLES)
}

fn described_by(ids: [Option<&str>; 2]) -> Option<String> {
    let ids: Vec<&str> = ids.into_iter().flatten().collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}
