use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, not_found, see_other},
        href, page, route,
    },
    view::{View, attributes, view},
};
use ui::{
    components::button::{ButtonVariant, button},
    layout::stack::stack,
    shell::Tab,
};

use super::{super::workouts_page, parent, requested_plan, workout_id};
use crate::{
    auth::{clock, require_user},
    pool,
    shell::shell,
};

#[page]
pub(crate) async fn archive_workout_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let pointing_here = super::delete::pointing_at(cx, user, &workout).await?;
    Ok(view! {
        shell(
            title: "Archive Workout?",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout)),
            <p>
                (format!(
                    "You\u{2019}ve done Sessions of \u{201c}{}\u{201d}, so it\u{2019}s archived instead of deleted. Its Sessions and plan are kept, and you can unarchive it.",
                    workout.name,
                ))
            </p>
            if !pointing_here.is_empty() {
                <p>
                    (format!("It will no longer be the next Workout after {}.", pointing_here.join(", ")))
                </p>
            }
            <form method="post" action=(href!(archive_workout, workout_id: workout.id.get()))>
                stack(
                    button(
                        variant: ButtonVariant::Destructive,
                        attrs: attributes! { type="submit" },
                        "Archive Workout"
                    )
                )
            </form>
        )
    })
}

#[route(POST)]
async fn archive_workout(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let mut tx = db::write_tx(pool(cx)).await?;
    let archived = db::workouts::archive(&mut tx, user, workout.id, clock(cx).now()).await?;
    tx.commit().await?;
    if !archived {
        return Err(not_found().into());
    }
    Ok(see_other(href!(workouts_page).resolve(cx)))
}
