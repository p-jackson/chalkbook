use db::exercises::{Removed, Updated};
use domain::{exercise::Exercise, model::ExerciseId};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Form,
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, module_param, page, query_params, route,
    },
    view::{View, attributes, component, view},
};
use ui::{
    components::{
        alert::alert,
        button::{ButtonVariant, button},
    },
    layout::{Gap, section::section, stack::stack},
    shell::Tab,
    text::note,
};

use super::{Errors, SettingsForm, parent, settings_form, unarchive_notice};
use crate::{
    app::_logged_in::progress,
    auth::{self, require_user},
    pool,
    shell::{back_override, shell},
};

module_param!(pub(crate) exercise_id: i64 else not_found);

#[query_params]
#[derive(Serialize)]
struct ExerciseQuery {
    back: Option<String>,
    saved: Option<bool>,
}

impl ExerciseQuery {
    fn keeping_back(cx: &Cx) -> Self {
        Self {
            back: back_override(cx).map(str::to_owned),
            saved: None,
        }
    }
}

#[page]
async fn exercise_page(cx: &Cx) -> Result<impl View> {
    let exercise = requested_exercise(cx).await?;
    let saved = query_params::<ExerciseQuery>(cx).is_ok_and(|query| query.saved == Some(true));
    let form = SettingsForm::of(&exercise);
    Ok(view! {
        exercise_screen(exercise: exercise, saved: saved, form: form, errors: Errors::default())
    })
}

#[page(POST)]
async fn save_exercise(cx: &Cx, Form(form): Form<SettingsForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let exercise = requested_exercise(cx).await?;
    let errors = match form.check() {
        Err(errors) => errors,
        Ok((name, load_step)) => {
            let mut tx = db::write_tx(pool(cx)).await?;
            let updated =
                db::exercises::update(&mut tx, user, exercise.id, &name, load_step).await?;
            tx.commit().await?;
            match updated {
                Updated::Saved => {
                    let saved =
                        href!(exercise_page, exercise_id: exercise.id.get()).query(ExerciseQuery {
                            saved: Some(true),
                            ..ExerciseQuery::keeping_back(cx)
                        });
                    return Err(see_other(saved.resolve(cx)).into());
                }
                Updated::NameTaken(holder) => Errors::name_taken_by(holder),
                Updated::NotFound => return Err(not_found().into()),
            }
        }
    };
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        exercise_screen(exercise: exercise, saved: false, form: form, errors: errors)
    })
}

#[route(POST "./remove")]
async fn remove_exercise(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let id = ExerciseId::new(*exercise_id(cx)?);
    let mut tx = db::write_tx(pool(cx)).await?;
    let removed = db::exercises::remove(&mut tx, user, id, auth::clock(cx).now()).await?;
    tx.commit().await?;
    match removed {
        Removed::Deleted | Removed::Archived => {
            Ok(see_other(href!(progress::progress_page).resolve(cx)))
        }
        Removed::NotFound => Err(not_found().into()),
    }
}

#[route(POST "./unarchive")]
async fn unarchive_exercise(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let id = ExerciseId::new(*exercise_id(cx)?);
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::exercises::unarchive(&mut tx, user, id).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    let exercise =
        href!(exercise_page, exercise_id: id.get()).query(ExerciseQuery::keeping_back(cx));
    Ok(see_other(exercise.resolve(cx)))
}

pub(crate) fn exercise_href(cx: &Cx, id: ExerciseId) -> String {
    href!(exercise_page, exercise_id: id.get()).resolve(cx)
}

pub(crate) fn exercise_href_back_to(cx: &Cx, id: ExerciseId, back: String) -> String {
    let query = ExerciseQuery {
        back: Some(back),
        saved: None,
    };
    href!(exercise_page, exercise_id: id.get())
        .query(query)
        .resolve(cx)
}

pub(super) fn unarchive_href(cx: &Cx, id: ExerciseId) -> String {
    href!(unarchive_exercise, exercise_id: id.get())
        .query(ExerciseQuery::keeping_back(cx))
        .resolve(cx)
}

async fn requested_exercise(cx: &Cx) -> Result<Exercise> {
    let user = require_user(cx).await?;
    let id = ExerciseId::new(*exercise_id(cx)?);
    let exercise = db::exercises::find(pool(cx), user, id).await?;
    Ok(exercise.ok_or_not_found()?)
}

#[component]
async fn exercise_screen(
    cx: &Cx,
    exercise: Exercise,
    saved: bool,
    form: SettingsForm,
    errors: Errors,
) -> Result<impl View> {
    let id = exercise.id.get();
    let save = href!(save_exercise, exercise_id: id).query(ExerciseQuery::keeping_back(cx));
    Ok(view! {
        shell(
            title: exercise.name.clone(),
            tab: Tab::Progress,
            parent: Some(parent(cx)),
            if saved {
                alert(attrs: attributes! { role="status" }, "Saved")
            }
            if exercise.archived {
                unarchive_notice(exercise: exercise.clone())
            }
            section(title: "History", note("No Sessions yet"))
            section(
                title: "Settings",
                gap: Gap::Lg,
                settings_form(
                    action: save.resolve(cx),
                    submit: "Save",
                    form: form,
                    errors: errors,
                )
            )
            if !exercise.archived {
                <form method="post" action=(href!(remove_exercise, exercise_id: id))>
                    stack(
                        gap: Gap::Sm,
                        button(
                            variant: ButtonVariant::Outline,
                            attrs: attributes! { type="submit" },
                            "Remove Exercise"
                        )
                        note("An Exercise you\u{2019}ve used is archived, so its history is kept. One you haven\u{2019}t is deleted.")
                    )
                </form>
            }
        )
    })
}
