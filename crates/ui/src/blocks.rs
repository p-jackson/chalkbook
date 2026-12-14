/// A list row that picks something.
pub mod choice_row;
/// A list row in Edit mode.
pub mod edit_row;
/// What a list or page shows before there's anything in it.
pub mod empty_state;
/// A Session Exercise's Last Time and Best, under its heading.
pub mod history_lines;
/// A list of rows, most often links, such as a user's Exercises.
pub mod link_list;
/// A grid of buttons where one is the current choice.
pub mod option_grid;
/// A labelled password input with a Show/Hide toggle.
pub mod password_field;
/// Links that switch between ranges of a page, such as how far back its charts
/// go.
pub mod range_links;
/// A search box for a list.
pub mod search_form;
/// A chart of one value per Session, drawn as inline SVG.
pub mod session_chart;
/// A Set of a Session as a box to tap, and the grid of them.
pub mod set_box;
/// The bottom sheet where one Set is entered, with its keypad.
pub mod set_sheet;
/// The question whether to start a Session, after a Set is filled in first.
pub mod start_prompt;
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
        .chain(history_lines::EXAMPLES)
        .chain(link_list::EXAMPLES)
        .chain(choice_row::EXAMPLES)
        .chain(edit_row::EXAMPLES)
        .chain(option_grid::EXAMPLES)
        .chain(stepper::EXAMPLES)
        .chain(range_links::EXAMPLES)
        .chain(search_form::EXAMPLES)
        .chain(session_chart::EXAMPLES)
        .chain(set_box::EXAMPLES)
        .chain(set_sheet::EXAMPLES)
        .chain(start_prompt::EXAMPLES)
}

fn described_by(ids: [Option<&str>; 2]) -> Option<String> {
    let ids: Vec<&str> = ids.into_iter().flatten().collect();
    (!ids.is_empty()).then(|| ids.join(" "))
}
