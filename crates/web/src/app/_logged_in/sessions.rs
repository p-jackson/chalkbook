//! `/sessions`: the Sessions tab.

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};
use ui::{blocks::empty_state::empty_state, shell::Tab};

use crate::shell::shell;

/// Every Session, newest first. Until Sessions can be logged (a later slice),
/// only its empty state.
#[page]
pub(crate) async fn sessions_page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Sessions",
            tab: Tab::Sessions,
            empty_state(
                title: "No Sessions yet",
                description: "Every Session you log shows up here, newest first.",
            )
        )
    })
}
