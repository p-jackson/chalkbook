use domain::{model::UserId, workout::Workout};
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

use db::workouts::Deleted;

use super::{super::workouts_page, parent, requested_plan, workout_id};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn delete_workout_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    if db::workouts::followed(pool(cx), user, workout.id).await? {
        return Err(see_other(archive_href(cx, &workout)).into());
    }
    let pointing_here = pointing_at(cx, user, &workout).await?;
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
    match deleted {
        Deleted::Deleted => Ok(see_other(href!(workouts_page).resolve(cx))),
        Deleted::Followed => Ok(see_other(archive_href(cx, &workout))),
        Deleted::NotFound => Err(not_found().into()),
    }
}

fn archive_href(cx: &Cx, workout: &Workout) -> String {
    href!(super::archive::archive_workout_page, workout_id: workout.id.get()).resolve(cx)
}

pub(super) async fn pointing_at(cx: &Cx, user: UserId, workout: &Workout) -> Result<Vec<String>> {
    Ok(db::workouts::active(pool(cx), user)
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
        .collect())
}
