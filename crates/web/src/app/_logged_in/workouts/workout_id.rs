use domain::{
    model::WorkoutId,
    planned_set,
    workout::{Direction, Plan, PlannedExercise, Workout},
};
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{error::RouterErrorExt as _, href, module_param, page, query_params},
    view::{View, component, view},
};
use ui::{
    blocks::{
        edit_row::{Place, edit_row},
        link_list::{LinkRowKind, link_list, link_row},
    },
    layout::section::{SectionAction, section},
    shell::Tab,
    text::note,
};

use crate::{
    auth::require_user,
    pool,
    shell::{Parent, shell},
};

pub(crate) mod delete;
pub(crate) mod exercises;
pub(crate) mod name;
pub(crate) mod next;

use exercises::planned_exercise_id;

module_param!(pub(crate) workout_id: i64 else not_found);

#[query_params]
#[derive(Serialize)]
struct EditQuery {
    edit: Option<bool>,
}

impl EditQuery {
    const ON: Self = Self { edit: Some(true) };

    fn is_on(cx: &Cx) -> bool {
        query_params::<Self>(cx).is_ok_and(|query| query.edit == Some(true))
    }
}

fn edit_action(editing: bool, edit: String, done: String) -> SectionAction {
    let (label, href) = if editing {
        ("Done", done)
    } else {
        ("Edit", edit)
    };
    SectionAction {
        label: label.to_owned(),
        href,
    }
}

#[derive(Deserialize)]
pub(crate) struct ShiftForm {
    pub(crate) direction: ShiftDirection,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ShiftDirection {
    Up,
    Down,
}

impl From<ShiftDirection> for Direction {
    fn from(direction: ShiftDirection) -> Self {
        match direction {
            ShiftDirection::Up => Self::Up,
            ShiftDirection::Down => Self::Down,
        }
    }
}

#[page]
async fn workout_page(cx: &Cx) -> Result<impl View> {
    let Plan { workout, exercises } = requested_plan(cx).await?;
    let id = workout.id.get();
    let editing = EditQuery::is_on(cx);
    let edit = (!exercises.is_empty()).then(|| {
        edit_action(
            editing,
            editing_href(cx, workout.id),
            workout_href(cx, workout.id),
        )
    });
    Ok(view! {
        shell(
            title: workout.name.clone(),
            tab: Tab::Workouts,
            parent: Some(super::parent(cx)),
            link_list(
                link_row(
                    label: "Name",
                    href: href!(name::name_page, workout_id: id).resolve(cx),
                    value: Some(workout.name.clone()),
                )
                link_row(
                    label: "Next Workout",
                    href: href!(next::next_page, workout_id: id).resolve(cx),
                    value: Some(next_value(&workout)),
                )
            )
            section(
                title: "Exercises",
                action: edit,
                link_list(
                    planned_exercise_rows(
                        workout: workout.id,
                        exercises: exercises,
                        editing: editing,
                    )
                    if !editing {
                        link_row(
                            label: "Add exercise",
                            href: href!(exercises::new::add_exercise_page, workout_id: id).resolve(cx),
                            kind: LinkRowKind::Add,
                        )
                    }
                )
                note("Changes save as you go.")
            )
            if !editing {
                link_list(
                    link_row(
                        label: "Delete Workout",
                        href: href!(delete::delete_workout_page, workout_id: id).resolve(cx),
                    )
                )
            }
        )
    })
}

#[component]
async fn planned_exercise_rows(
    cx: &Cx,
    workout: WorkoutId,
    exercises: Vec<PlannedExercise>,
    editing: bool,
) -> Result<impl View> {
    let count = exercises.len();
    Ok(view! {
        for (index, planned) in exercises.into_iter().enumerate() {
            if editing {
                edit_row(
                    id: planned_exercise_id::row_id(planned.id),
                    place: Place::of(index, count),
                    remove: planned_exercise_id::remove_href(cx, workout, planned.id),
                    shift: planned_exercise_id::shift_href(cx, workout, planned.id),
                    detail: set_summary(&planned),
                    label: planned.name,
                )
            } else {
                link_row(
                    href: planned_exercise_id::planned_exercise_href(cx, workout, planned.id),
                    detail: set_summary(&planned),
                    label: planned.name,
                )
            }
        }
    })
}

fn set_summary(planned: &PlannedExercise) -> Vec<String> {
    if planned.sets.is_empty() {
        vec!["No sets".to_owned()]
    } else {
        planned_set::summarize(planned.sets.iter().map(|set| set.targets))
    }
}

fn next_value(workout: &Workout) -> String {
    match &workout.next {
        None => "None".to_owned(),
        Some(next) if next.id == workout.id => "Repeats".to_owned(),
        Some(next) => next.name.clone(),
    }
}

pub(crate) fn workout_href(cx: &Cx, id: WorkoutId) -> String {
    href!(workout_page, workout_id: id.get()).resolve(cx)
}

fn editing_href(cx: &Cx, id: WorkoutId) -> String {
    href!(workout_page, workout_id: id.get())
        .query(EditQuery::ON)
        .resolve(cx)
}

fn editing_row_href(cx: &Cx, id: WorkoutId, row: String) -> String {
    href!(workout_page, workout_id: id.get())
        .query(EditQuery::ON)
        .fragment(row)
        .resolve(cx)
}

fn parent(cx: &Cx, workout: &Workout) -> Parent {
    Parent {
        href: workout_href(cx, workout.id),
        title: workout.name.clone(),
    }
}

async fn requested_plan(cx: &Cx) -> Result<Plan> {
    let user = require_user(cx).await?;
    let id = WorkoutId::new(*workout_id(cx)?);
    let plan = db::workouts::plan(pool(cx), user, id).await?;
    Ok(plan.ok_or_not_found()?)
}
