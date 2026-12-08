use db::workouts::NewWorkout;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::see_other, href, page},
    view::{View, component, view},
};
use ui::shell::Tab;

use super::{NameForm, name_form, name_taken, parent, workout_id::workout_href};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn new_workout_page(cx: &Cx) -> Result<impl View> {
    Ok(view! { new_workout_screen(form: NameForm::default(), error: None) })
}

#[page(POST)]
async fn create_workout(cx: &Cx, Form(form): Form<NameForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let error = match form.check() {
        Err(error) => error,
        Ok(name) => {
            let mut tx = db::write_tx(pool(cx)).await?;
            let created = db::workouts::create(&mut tx, user, &name).await?;
            tx.commit().await?;
            match created {
                NewWorkout::Created(id) => return Err(see_other(workout_href(cx, id)).into()),
                NewWorkout::NameTaken(holder) => name_taken(&holder),
            }
        }
    };
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        new_workout_screen(form: form, error: Some(error))
    })
}

#[component]
async fn new_workout_screen(cx: &Cx, form: NameForm, error: Option<String>) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "New Workout",
            tab: Tab::Workouts,
            parent: Some(parent(cx)),
            name_form(
                action: href!(create_workout).resolve(cx),
                submit: "Add Workout",
                form: form,
                error: error,
            )
        )
    })
}
