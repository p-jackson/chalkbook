use db::workouts::Renamed;
use domain::workout::Workout;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Form,
        error::{not_found, see_other},
        href, page,
    },
    view::{View, component, view},
};
use ui::shell::Tab;

use super::{
    super::{NameForm, name_form, name_taken},
    parent, requested_plan, workout_href, workout_id,
};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn name_page(cx: &Cx) -> Result<impl View> {
    let workout = requested_plan(cx).await?.workout;
    let form = NameForm {
        name: workout.name.clone(),
    };
    Ok(view! { name_screen(workout: workout, form: form, error: None) })
}

#[page(POST)]
async fn rename_workout(cx: &Cx, Form(form): Form<NameForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workout = requested_plan(cx).await?.workout;
    let error = match form.check() {
        Err(error) => error,
        Ok(name) => {
            let mut tx = db::write_tx(pool(cx)).await?;
            let renamed = db::workouts::rename(&mut tx, user, workout.id, &name).await?;
            tx.commit().await?;
            match renamed {
                Renamed::Saved => return Err(see_other(workout_href(cx, workout.id)).into()),
                Renamed::NameTaken(holder) => name_taken(&holder),
                Renamed::NotFound => return Err(not_found().into()),
            }
        }
    };
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        name_screen(workout: workout, form: form, error: Some(error))
    })
}

#[component]
async fn name_screen(
    cx: &Cx,
    workout: Workout,
    form: NameForm,
    error: Option<String>,
) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Rename Workout",
            tab: Tab::Workouts,
            parent: Some(parent(cx, &workout)),
            name_form(
                action: href!(rename_workout, workout_id: workout.id.get()).resolve(cx),
                submit: "Save",
                form: form,
                error: error,
            )
        )
    })
}
