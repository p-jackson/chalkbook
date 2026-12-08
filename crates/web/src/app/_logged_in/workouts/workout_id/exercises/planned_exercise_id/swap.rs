use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{RouterErrorExt as _, SeeOther, see_other},
        href, page, route,
    },
    view::{View, view},
};
use ui::{shell::Tab, text::note};

use super::{
    super::super::workout_id, parent, planned_exercise_href, planned_exercise_id,
    requested_planned_exercise,
};
use crate::{
    auth::require_user,
    exercise_picker::{PickForm, Picked, exercise_picker, pick},
    pool,
    shell::shell,
};

#[page]
pub(crate) async fn swap_page(cx: &Cx) -> Result<impl View> {
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let (in_workout, replacing) = (workout.id.get(), planned.id.get());
    let search = href!(swap_page, workout_id: in_workout, planned_exercise_id: replacing);
    let pick = href!(swap_exercise, workout_id: in_workout, planned_exercise_id: replacing);
    Ok(view! {
        shell(
            title: "Swap exercise",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout, &planned)),
            note(
                (format!(
                    "The Planned Sets stay, but {}\u{2019}s history here won\u{2019}t carry over.",
                    planned.name,
                ))
            )
            exercise_picker(search: search.resolve(cx), pick: pick.resolve(cx))
        )
    })
}

#[route(POST)]
async fn swap_exercise(cx: &Cx, Form(form): Form<PickForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let exercise = match pick(&mut tx, user, form).await? {
        Picked::Exercise(exercise) => exercise,
        Picked::SearchAgain(query) => {
            let picker = href!(
                swap_page,
                workout_id: workout.id.get(),
                planned_exercise_id: planned.id.get()
            );
            return Ok(see_other(picker.query(query).resolve(cx)));
        }
    };
    let swapped = db::planned_exercises::swap(&mut tx, user, planned.id, exercise).await?;
    let swapped = swapped.ok_or_not_found()?;
    tx.commit().await?;
    Ok(see_other(planned_exercise_href(cx, workout.id, swapped)))
}
