use topcoat::{
    Result,
    context::Cx,
    router::{Slot, layout, page},
    view::{View, view},
};
use ui::{blocks::empty_state::empty_state, shell::Tab};

use crate::{auth::require_user, shell::shell};

pub(crate) mod account;
pub(crate) mod exercises;
pub(crate) mod progress;
pub(crate) mod sessions;
pub(crate) mod workouts;

#[layout]
async fn logged_in_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    require_user(cx).await?;
    Ok(view! { (slot) })
}

#[page]
pub(crate) async fn home(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Today",
            tab: Tab::Today,
            empty_state(
                title: "No Workouts yet",
                description: "Once you have a Workout, the next one to do shows up here, ready to begin.",
            )
        )
    })
}
