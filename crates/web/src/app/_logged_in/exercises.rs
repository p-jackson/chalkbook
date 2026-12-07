use domain::{
    exercise::{Exercise, ExerciseName, ExerciseNameError, NAME_MAX_CHARS},
    kg,
    model::Kg,
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, see_other},
        href, route,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::text_field::text_field,
    components::{
        alert::{alert, alert_description, alert_title},
        button::{ButtonVariant, button},
    },
    layout::{Gap, stack::stack},
};

use crate::{app::_logged_in::progress, shell::Parent};

pub(crate) mod exercise_id;
pub(crate) mod new;

const NAME_BLANK: &str = "Enter a name";
const NAME_ARCHIVED: &str = "That name belongs to an archived Exercise";
const LOAD_STEP_INVALID: &str = "Enter a number above 0 with at most 2 decimals, or leave it blank";

#[route(GET)]
async fn exercises_live_on_progress(cx: &Cx) -> Result<SeeOther> {
    Ok(see_other(href!(progress::progress_page).resolve(cx)))
}

fn parent(cx: &Cx) -> Parent {
    Parent {
        href: href!(progress::progress_page).resolve(cx),
        title: "Progress",
    }
}

#[derive(Default, Deserialize)]
struct SettingsForm {
    name: String,
    load_step: String,
}

impl SettingsForm {
    fn of(exercise: &Exercise) -> Self {
        Self {
            name: exercise.name.clone(),
            load_step: exercise
                .load_step
                .map_or_else(String::new, |load_step| load_step.to_string()),
        }
    }

    fn check(&self) -> Result<(ExerciseName, Option<Kg>), Errors> {
        let name = ExerciseName::parse(&self.name).map_err(|error| match error {
            ExerciseNameError::Blank => NAME_BLANK.to_owned(),
            ExerciseNameError::TooLong => {
                format!("Name must be at most {NAME_MAX_CHARS} characters")
            }
        });
        let load_step = if self.load_step.trim().is_empty() {
            Ok(None)
        } else {
            kg::parse(&self.load_step)
                .map(Some)
                .ok_or(LOAD_STEP_INVALID)
        };
        match (name, load_step) {
            (Ok(name), Ok(load_step)) => Ok((name, load_step)),
            (name, load_step) => Err(Errors {
                name: name.err(),
                load_step: load_step.err(),
                archived: None,
            }),
        }
    }
}

#[derive(Default)]
struct Errors {
    name: Option<String>,
    load_step: Option<&'static str>,
    archived: Option<Exercise>,
}

impl Errors {
    fn name_taken_by(holder: Exercise) -> Self {
        if holder.archived {
            Self {
                name: Some(NAME_ARCHIVED.to_owned()),
                archived: Some(holder),
                ..Self::default()
            }
        } else {
            Self {
                name: Some(format!(
                    "You already have an Exercise called \u{201c}{}\u{201d}",
                    holder.name
                )),
                ..Self::default()
            }
        }
    }
}

#[component]
async fn settings_form(
    cx: &Cx,
    action: String,
    submit: &'static str,
    form: SettingsForm,
    errors: Errors,
) -> Result<impl View> {
    Ok(view! {
        if let Some(archived) = errors.archived {
            unarchive_notice(exercise: archived)
        }
        <form method="post" action=(action) novalidate=(true)>
            stack(
                gap: Gap::Lg,
                text_field(
                    label: "Name",
                    error: errors.name,
                    attrs: attributes! {
                        name="name"
                        value=(form.name)
                        autocomplete="off"
                        autocapitalize="words"
                    },
                )
                text_field(
                    label: "Load Step (kg)",
                    description: Some(
                        "Optional. Your usual jump between Loads, such as 1.25 for a barbell lift.".to_owned(),
                    ),
                    error: errors.load_step.map(str::to_owned),
                    attrs: attributes! {
                        name="load_step"
                        value=(form.load_step)
                        inputmode="decimal"
                        autocomplete="off"
                    },
                )
                button(attrs: attributes! { type="submit" }, (submit))
            )
        </form>
    })
}

#[component]
async fn unarchive_notice(cx: &Cx, exercise: Exercise) -> Result<impl View> {
    let action = exercise_id::unarchive_href(cx, exercise.id);
    Ok(view! {
        alert(
            stack(
                stack(
                    gap: Gap::Xs,
                    alert_title((format!("\u{201c}{}\u{201d} is archived", exercise.name)))
                    alert_description("It\u{2019}s hidden when you pick an Exercise, but its history is kept.")
                )
                <form method="post" action=(action)>
                    stack(
                        button(
                            variant: ButtonVariant::Outline,
                            attrs: attributes! { type="submit" },
                            "Unarchive"
                        )
                    )
                </form>
            )
        )
    })
}
