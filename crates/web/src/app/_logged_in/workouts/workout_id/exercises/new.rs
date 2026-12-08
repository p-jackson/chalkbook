use domain::planned_set::Targets;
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
use ui::shell::Tab;

use super::{
    super::{parent, requested_plan, workout_id},
    planned_exercise_id::planned_exercise_href,
};
use crate::{
    auth::require_user,
    exercise_picker::{PickForm, Picked, exercise_picker, pick},
    pool,
    shell::shell,
};

#[page]
pub(crate) async fn add_exercise_page(cx: &Cx) -> Result<impl View> {
    let workout = requested_plan(cx).await?.workout;
    let id = workout.id.get();
    Ok(view! {
        shell(
            title: "Add exercise",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout)),
            exercise_picker(
                search: href!(add_exercise_page, workout_id: id).resolve(cx),
                pick: href!(add_exercise, workout_id: id).resolve(cx),
            )
        )
    })
}

#[route(POST)]
async fn add_exercise(cx: &Cx, Form(form): Form<PickForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let mut tx = db::write_tx(pool(cx)).await?;
    let exercise = match pick(&mut tx, user, form).await? {
        Picked::Exercise(exercise) => exercise,
        Picked::SearchAgain(query) => {
            let picker = href!(add_exercise_page, workout_id: workout.id.get()).query(query);
            return Ok(see_other(picker.resolve(cx)));
        }
    };
    let added =
        db::planned_exercises::add(&mut tx, user, workout.id, exercise, &[Targets::EMPTY]).await?;
    let added = added.ok_or_not_found()?;
    tx.commit().await?;
    Ok(see_other(planned_exercise_href(cx, workout.id, added)))
}
