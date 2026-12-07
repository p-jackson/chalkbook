use db::exercises::NewExercise;
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Form, error::see_other, href, page},
    view::{View, component, view},
};
use ui::shell::Tab;

use super::{Errors, SettingsForm, exercise_id::exercise_href, parent, settings_form};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn new_exercise_page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        new_exercise_screen(form: SettingsForm::default(), errors: Errors::default())
    })
}

#[page(POST)]
async fn create_exercise(cx: &Cx, Form(form): Form<SettingsForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let errors = match form.check() {
        Err(errors) => errors,
        Ok((name, load_step)) => {
            let mut tx = db::write_tx(pool(cx)).await?;
            let created = db::exercises::create(&mut tx, user, &name, load_step).await?;
            tx.commit().await?;
            match created {
                NewExercise::Created(id) => {
                    return Err(see_other(exercise_href(cx, id)).into());
                }
                NewExercise::NameTaken(holder) => Errors::name_taken_by(holder),
            }
        }
    };
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        new_exercise_screen(form: form, errors: errors)
    })
}

#[component]
async fn new_exercise_screen(cx: &Cx, form: SettingsForm, errors: Errors) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "New Exercise",
            tab: Tab::Progress,
            parent: Some(parent(cx)),
            settings_form(
                action: href!(create_exercise).resolve(cx),
                submit: "Add Exercise",
                form: form,
                errors: errors,
            )
        )
    })
}
