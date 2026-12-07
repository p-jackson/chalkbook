use domain::exercise::Exercise;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, component, view},
};
use ui::{
    blocks::{
        empty_state::empty_state,
        link_list::{LinkRowKind, link_list, link_row},
    },
    layout::section::section,
    shell::Tab,
};

use crate::{
    app::_logged_in::exercises::{exercise_id::exercise_href, new},
    auth::require_user,
    pool,
    shell::shell,
};

#[page]
pub(crate) async fn progress_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let active = db::exercises::active(pool(cx), user).await?;
    let archived = db::exercises::archived(pool(cx), user).await?;
    Ok(view! {
        shell(
            title: "Progress",
            tab: Tab::Progress,
            if active.is_empty() {
                empty_state(
                    title: "No Exercises yet",
                    description: "Add the Exercises you do, and each one's progress shows up here.",
                )
            }
            section(
                title: "Exercises",
                link_list(
                    link_row(
                        label: "New Exercise",
                        href: href!(new::new_exercise_page).resolve(cx),
                        kind: LinkRowKind::Add,
                    )
                    exercise_rows(exercises: active)
                )
            )
            if !archived.is_empty() {
                section(title: "Archived", link_list(exercise_rows(exercises: archived)))
            }
        )
    })
}

#[component]
async fn exercise_rows(cx: &Cx, exercises: Vec<Exercise>) -> Result<impl View> {
    Ok(view! {
        for exercise in exercises {
            link_row(
                label: exercise.name,
                href: exercise_href(cx, exercise.id),
            )
        }
    })
}
