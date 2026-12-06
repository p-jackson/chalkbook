//! `/workouts`: the Workouts tab.

use topcoat::{
    Result,
    context::Cx,
    router::page,
    view::{View, view},
};
use ui::{blocks::empty_state::empty_state, shell::Tab};

use crate::shell::shell;

/// The user's Workouts. Until they can be made (a later slice), only its
/// empty state.
#[page]
pub(crate) async fn workouts_page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Workouts",
            tab: Tab::Workouts,
            empty_state(
                title: "No Workouts yet",
                description: "Workouts are the plans you follow in the gym, such as \u{201c}Powerlifting Focus Day 2\u{201d}.",
            )
        )
    })
}
