use domain::model::WorkoutId;
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, page, route,
    },
    view::{View, attributes, view},
};
use ui::{
    blocks::{choice_row::choice_row, link_list::link_list},
    shell::Tab,
    text::note,
};

use super::{parent, requested_plan, workout_href, workout_id};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn next_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let others: Vec<_> = db::workouts::active(pool(cx), user)
        .await?
        .into_iter()
        .filter(|other| other.id != workout.id)
        .collect();
    let next = workout.next.as_ref().map(|next| next.id);
    Ok(view! {
        shell(
            title: "Next Workout",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout)),
            note((format!("The Workout that usually follows \u{201c}{}\u{201d}.", workout.name)))
            <form method="post" action=(href!(pick_next, workout_id: workout.id.get()))>
                link_list(
                    choice_row(
                        label: "None",
                        selected: next.is_none(),
                        attrs: attributes! { name="next" value="" },
                    )
                    choice_row(
                        label: "This Workout (repeats)",
                        selected: next == Some(workout.id),
                        attrs: attributes! { name="next" value=(workout.id.get()) },
                    )
                    for other in others {
                        choice_row(
                            label: other.name,
                            selected: next == Some(other.id),
                            attrs: attributes! { name="next" value=(other.id.get()) },
                        )
                    }
                )
            </form>
        )
    })
}

#[derive(Deserialize)]
struct NextForm {
    next: String,
}

#[route(POST)]
async fn pick_next(cx: &Cx, Form(form): Form<NextForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let next = if form.next.is_empty() {
        None
    } else {
        let id = form.next.parse().ok();
        Some(WorkoutId::new(
            id.ok_or_bad_request("next isn't a Workout's id")?,
        ))
    };
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::workouts::set_next(&mut tx, user, workout.id, next).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    Ok(see_other(workout_href(cx, workout.id)))
}
