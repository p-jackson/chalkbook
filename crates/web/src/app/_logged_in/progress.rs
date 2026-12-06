//! `/progress`: the Progress tab.

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};
use ui::{blocks::empty_state::empty_state, shell::Tab};

use crate::shell::shell;

/// Charts of each Exercise's history. Until there's history (a later slice),
/// only its empty state.
#[page]
pub(crate) async fn progress_page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Progress",
            tab: Tab::Progress,
            empty_state(
                title: "Nothing yet",
                description: "Once you've logged some Sessions, each Exercise's progress shows up here.",
            )
        )
    })
}
