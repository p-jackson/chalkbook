use domain::workout::{NextWorkout, Workout, WorkoutName};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{
        empty_state::empty_state,
        link_list::{LinkRowKind, link_list, link_row},
        text_field::text_field,
    },
    components::button::button,
    layout::{Gap, section::section, stack::stack},
    shell::Tab,
};

use crate::{
    auth::require_user,
    name_error, pool,
    shell::{Parent, shell},
};

pub(crate) mod new;
pub(crate) mod workout_id;

#[page]
pub(crate) async fn workouts_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let workouts = db::workouts::active(pool(cx), user).await?;
    let archived = db::workouts::archived(pool(cx), user).await?;
    Ok(view! {
        shell(
            title: "Workouts",
            tab: Tab::Workouts,
            if workouts.is_empty() {
                empty_state(
                    title: "No Workouts yet",
                    description: "Workouts are the plans you follow in the gym, such as \u{201c}Powerlifting Focus Day 2\u{201d}.",
                )
            }
            link_list(
                link_row(
                    label: "New Workout",
                    href: href!(new::new_workout_page).resolve(cx),
                    kind: LinkRowKind::Add,
                )
                for workout in workouts {
                    link_row(
                        href: workout_id::workout_href(cx, workout.id),
                        detail: followed_by(&workout).into_iter().collect::<Vec<_>>(),
                        label: workout.name,
                    )
                }
            )
            if !archived.is_empty() {
                section(
                    title: "Archived",
                    link_list(
                        for workout in archived {
                            link_row(
                                href: workout_id::workout_href(cx, workout.id),
                                label: workout.name,
                            )
                        }
                    )
                )
            }
        )
    })
}

fn followed_by(workout: &Workout) -> Option<String> {
    let NextWorkout { id, name } = workout.next.as_ref()?;
    Some(if *id == workout.id {
        "Repeats".to_owned()
    } else {
        format!("Next: {name}")
    })
}

fn parent(cx: &Cx) -> Parent {
    Parent {
        href: href!(workouts_page).resolve(cx),
        title: "Workouts".to_owned(),
    }
}

#[derive(Default, Deserialize)]
struct NameForm {
    name: String,
}

impl NameForm {
    fn check(&self) -> Result<WorkoutName, String> {
        WorkoutName::parse(&self.name).map_err(name_error::text)
    }
}

fn name_taken(holder: &str) -> String {
    format!("You already have a Workout called \u{201c}{holder}\u{201d}")
}

#[component]
async fn name_form(
    cx: &Cx,
    action: String,
    submit: &'static str,
    form: NameForm,
    error: Option<String>,
) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(action) novalidate=(true)>
            stack(
                gap: Gap::Lg,
                text_field(
                    label: "Name",
                    error: error,
                    attrs: attributes! {
                        name="name"
                        value=(form.name)
                        autocomplete="off"
                        autocapitalize="words"
                    },
                )
                button(attrs: attributes! { type="submit" }, (submit))
            )
        </form>
    })
}
