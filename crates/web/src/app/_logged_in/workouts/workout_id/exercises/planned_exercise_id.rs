use domain::{
    model::{PlannedExerciseId, WorkoutId},
    planned_set,
    workout::{Plan, PlannedExercise, PlannedSet, Workout},
};
use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, module_param, page, route,
    },
    view::{View, component, view},
};
use ui::{
    blocks::{
        choice_row::{ChoiceKind, choice_row},
        edit_row::{Place, edit_row},
        link_list::{link_list, link_row},
    },
    layout::{Gap, section::section, stack::stack},
    shell::Tab,
    text::note,
};

use super::super::{
    EditQuery, ShiftForm, edit_action, editing_href, editing_row_href, parent as workout_parent,
    requested_plan, workout_id,
};
use crate::{
    auth::require_user,
    pool,
    shell::{Parent, shell},
};

pub(crate) mod sets;
pub(crate) mod swap;

use sets::planned_set_id;

module_param!(pub(crate) planned_exercise_id: i64 else not_found);

#[page]
async fn planned_exercise_page(cx: &Cx) -> Result<impl View> {
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let editing = EditQuery::is_on(cx);
    let edit = (!planned.sets.is_empty()).then(|| {
        edit_action(
            editing,
            editing_sets_href(cx, workout.id, planned.id),
            planned_exercise_href(cx, workout.id, planned.id),
        )
    });
    let swap = href!(
        swap::swap_page,
        workout_id: workout.id.get(),
        planned_exercise_id: planned.id.get()
    );
    let add_set = href!(
        sets::add_set,
        workout_id: workout.id.get(),
        planned_exercise_id: planned.id.get()
    );
    Ok(view! {
        shell(
            title: planned.name.clone(),
            tab: Tab::Workouts,
            parent: Some(workout_parent(cx, &workout)),
            link_list(
                link_row(
                    label: "Exercise",
                    href: swap.resolve(cx),
                    value: Some(planned.name.clone()),
                )
            )
            section(
                title: "Planned Sets",
                action: edit,
                if !planned.sets.is_empty() {
                    link_list(
                        planned_set_rows(
                            workout: workout.id,
                            planned: planned.id,
                            sets: planned.sets.clone(),
                            editing: editing,
                        )
                    )
                }
                if !editing {
                    <form method="post" action=(add_set)>
                        stack(
                            gap: Gap::Sm,
                            link_list(
                                choice_row(
                                    label: "Add set",
                                    kind: ChoiceKind::Add,
                                )
                            )
                            if !planned.sets.is_empty() {
                                note("A new set copies the last one.")
                            }
                        )
                    </form>
                }
            )
        )
    })
}

#[component]
async fn planned_set_rows(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
    sets: Vec<PlannedSet>,
    editing: bool,
) -> Result<impl View> {
    let count = sets.len();
    Ok(view! {
        for (index, set) in sets.into_iter().enumerate() {
            if editing {
                edit_row(
                    id: planned_set_id::row_id(set.id),
                    label: set_title(index),
                    place: Place::of(index, count),
                    remove: planned_set_id::remove_href(cx, workout, planned, set.id),
                    shift: planned_set_id::shift_href(cx, workout, planned, set.id),
                    tag: Some(set.targets.set_type().label().to_owned()),
                    detail: planned_set::describe(set.targets).into_iter().collect::<Vec<_>>(),
                )
            } else {
                link_row(
                    label: set_title(index),
                    href: planned_set_id::planned_set_href(cx, workout, planned, set.id),
                    tag: Some(set.targets.set_type().label().to_owned()),
                    detail: planned_set::describe(set.targets).into_iter().collect::<Vec<_>>(),
                )
            }
        }
    })
}

#[route(POST "./shift")]
async fn shift_exercise(cx: &Cx, Form(form): Form<ShiftForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let found =
        db::planned_exercises::shift(&mut tx, user, planned.id, form.direction.into()).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    Ok(see_other(editing_row_href(
        cx,
        workout.id,
        row_id(planned.id),
    )))
}

#[route(POST "./remove")]
async fn remove_planned_exercise(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::planned_exercises::remove(&mut tx, user, planned.id).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    Ok(see_other(editing_href(cx, workout.id)))
}

fn set_title(index: usize) -> String {
    format!("Set {}", index + 1)
}

pub(crate) fn planned_exercise_href(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
) -> String {
    href!(planned_exercise_page, workout_id: workout.get(), planned_exercise_id: planned.get())
        .resolve(cx)
}

fn editing_sets_href(cx: &Cx, workout: WorkoutId, planned: PlannedExerciseId) -> String {
    href!(planned_exercise_page, workout_id: workout.get(), planned_exercise_id: planned.get())
        .query(EditQuery::ON)
        .resolve(cx)
}

fn editing_set_row_href(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
    row: String,
) -> String {
    href!(planned_exercise_page, workout_id: workout.get(), planned_exercise_id: planned.get())
        .query(EditQuery::ON)
        .fragment(row)
        .resolve(cx)
}

pub(crate) fn remove_href(cx: &Cx, workout: WorkoutId, planned: PlannedExerciseId) -> String {
    href!(remove_planned_exercise, workout_id: workout.get(), planned_exercise_id: planned.get())
        .resolve(cx)
}

pub(crate) fn shift_href(cx: &Cx, workout: WorkoutId, planned: PlannedExerciseId) -> String {
    href!(shift_exercise, workout_id: workout.get(), planned_exercise_id: planned.get()).resolve(cx)
}

pub(crate) fn row_id(planned: PlannedExerciseId) -> String {
    format!("exercise-{}", planned.get())
}

fn parent(cx: &Cx, workout: &Workout, planned: &PlannedExercise) -> Parent {
    Parent {
        href: planned_exercise_href(cx, workout.id, planned.id),
        title: planned.name.clone(),
    }
}

async fn requested_planned_exercise(cx: &Cx) -> Result<(Workout, PlannedExercise)> {
    let Plan { workout, exercises } = requested_plan(cx).await?;
    let id = PlannedExerciseId::new(*planned_exercise_id(cx)?);
    let planned = exercises.into_iter().find(|planned| planned.id == id);
    Ok((workout, planned.ok_or_not_found()?))
}
