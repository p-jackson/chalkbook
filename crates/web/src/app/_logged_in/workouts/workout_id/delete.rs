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
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn delete_workout_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let pointing_here: Vec<String> = db::workouts::active(pool(cx), user)
        .await?
        .into_iter()
        .filter(|other| {
            other.id != workout.id
                && other
                    .next
                    .as_ref()
                    .is_some_and(|next| next.id == workout.id)
        })
        .map(|other| format!("\u{201c}{}\u{201d}", other.name))
        .collect();
    Ok(view! {
        shell(
            title: "Delete Workout?",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout)),
            <p>
                (format!(
                    "\u{201c}{}\u{201d} and its plan will be gone for good. Your Exercises stay.",
                    workout.name,
                ))
            </p>
            if !pointing_here.is_empty() {
                <p>
                    (format!("It will no longer be the next Workout after {}.", pointing_here.join(", ")))
                </p>
            }
            <form method="post" action=(href!(delete_workout, workout_id: workout.id.get()))>
                stack(
                    button(
                        variant: ButtonVariant::Destructive,
                        attrs: attributes! { type="submit" },
                        "Delete Workout"
                    )
                )
            </form>
        )
    })
}

#[route(POST)]
async fn delete_workout(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let mut tx = db::write_tx(pool(cx)).await?;
    let deleted = db::workouts::delete(&mut tx, user, workout.id).await?;
    tx.commit().await?;
    if !deleted {
        return Err(not_found().into());
    }
    Ok(see_other(href!(workouts_page).resolve(cx)))
}
