use std::num::NonZeroU8;

use domain::{
    model::{PlannedExerciseId, PlannedSetId, Rpe, SetType, WorkoutId},
    planned_set::{self, Field, RangeBackwards, Step, Targets},
    workout::{PlannedExercise, PlannedSet, Workout},
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Form,
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, module_param, page, route,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{
        option_grid::{OptionColumns, option_button, option_grid},
        stepper::{CanStep, stepper},
    },
    components::{
        alert::{AlertVariant, alert},
        button::{ButtonVariant, button},
    },
    layout::{columns::columns, section::section, stack::stack},
    shell::Tab,
    text::note,
};

use super::super::{
    super::super::{ShiftForm, workout_id},
    editing_set_row_href, editing_sets_href, parent, planned_exercise_href, planned_exercise_id,
    requested_planned_exercise, set_title,
};
use crate::{auth::require_user, pool, shell::shell};

const RANGE_BACKWARDS: &str = "From can\u{2019}t be more than To";

module_param!(pub(crate) planned_set_id: i64 else not_found);

struct Requested {
    workout: Workout,
    planned: PlannedExercise,
    index: usize,
    set: PlannedSet,
}

#[page]
async fn planned_set_page(cx: &Cx) -> Result<impl View> {
    let requested = requested_set(cx).await?;
    Ok(view! { set_screen(requested: requested, error: None) })
}

#[derive(Deserialize)]
struct StepForm {
    field: String,
    step: StepDirection,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StepDirection {
    Down,
    Up,
    Clear,
}

impl From<StepDirection> for Step {
    fn from(step: StepDirection) -> Self {
        match step {
            StepDirection::Down => Self::Down,
            StepDirection::Up => Self::Up,
            StepDirection::Clear => Self::Clear,
        }
    }
}

#[page(POST)]
async fn step_target(cx: &Cx, Form(form): Form<StepForm>) -> Result<impl View> {
    let field = Field::from_key(&form.field).ok_or_bad_request("no such target")?;
    let requested = requested_set(cx).await?;
    let stepped = change_targets(cx, requested.set.id, |targets| {
        planned_set::step(targets, field, form.step.into())
    })
    .await?;
    match stepped {
        Ok(()) => Err(see_other(requested.href(cx)).into()),
        Err(RangeBackwards) => Ok(view! {
            (StatusCode::UNPROCESSABLE_ENTITY)
            set_screen(requested: requested, error: Some(RANGE_BACKWARDS))
        }),
    }
}

#[derive(Deserialize)]
struct TypeForm {
    set_type: String,
}

#[route(POST "./type")]
async fn change_type(cx: &Cx, Form(form): Form<TypeForm>) -> Result<SeeOther> {
    let set_type = SetType::from_key(&form.set_type).ok_or_bad_request("no such Set Type")?;
    let requested = requested_set(cx).await?;
    let Ok(()) = change_targets(cx, requested.set.id, |targets| {
        Ok::<_, std::convert::Infallible>(planned_set::with_type(targets, set_type))
    })
    .await?;
    Ok(see_other(requested.href(cx)))
}

#[derive(Deserialize)]
struct RpeForm {
    rpe_x10: String,
}

#[route(POST "./rpe")]
async fn change_rpe(cx: &Cx, Form(form): Form<RpeForm>) -> Result<SeeOther> {
    let rpe = if form.rpe_x10.is_empty() {
        None
    } else {
        let tenths = form.rpe_x10.parse().ok();
        Some(
            tenths
                .and_then(Rpe::from_tenths)
                .ok_or_bad_request("RPE is from 6 to 10 in half steps")?,
        )
    };
    let requested = requested_set(cx).await?;
    let Ok(()) = change_targets(cx, requested.set.id, |targets| {
        Ok::<_, std::convert::Infallible>(planned_set::with_rpe(targets, rpe))
    })
    .await?;
    Ok(see_other(requested.href(cx)))
}

#[route(POST "./duplicate")]
async fn duplicate_set(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let requested = requested_set(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let copy = db::planned_sets::duplicate(&mut tx, user, requested.set.id).await?;
    tx.commit().await?;
    Ok(see_other(planned_set_href(
        cx,
        requested.workout.id,
        requested.planned.id,
        copy.ok_or_not_found()?,
    )))
}

#[route(POST "./shift")]
async fn shift_set(cx: &Cx, Form(form): Form<ShiftForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let requested = requested_set(cx).await?;
    let set = requested.set.id;
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::planned_sets::shift(&mut tx, user, set, form.direction.into()).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    Ok(see_other(editing_set_row_href(
        cx,
        requested.workout.id,
        requested.planned.id,
        row_id(set),
    )))
}

#[route(POST "./remove")]
async fn remove_set(cx: &Cx) -> Result<SeeOther> {
    let requested = delete_requested(cx).await?;
    Ok(see_other(editing_sets_href(
        cx,
        requested.workout.id,
        requested.planned.id,
    )))
}

#[route(POST "./delete")]
async fn delete_set(cx: &Cx) -> Result<SeeOther> {
    let requested = delete_requested(cx).await?;
    Ok(see_other(planned_exercise_href(
        cx,
        requested.workout.id,
        requested.planned.id,
    )))
}

async fn delete_requested(cx: &Cx) -> Result<Requested> {
    let user = require_user(cx).await?;
    let requested = requested_set(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::planned_sets::delete(&mut tx, user, requested.set.id).await?;
    tx.commit().await?;
    if found {
        Ok(requested)
    } else {
        Err(not_found().into())
    }
}

async fn change_targets<E>(
    cx: &Cx,
    set: PlannedSetId,
    change: impl FnOnce(Targets) -> Result<Targets, E>,
) -> Result<Result<(), E>> {
    let user = require_user(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let current = db::planned_sets::targets(&mut tx, user, set).await?;
    let changed = match change(current.ok_or_not_found()?) {
        Ok(changed) => changed,
        Err(refused) => return Ok(Err(refused)),
    };
    db::planned_sets::update(&mut tx, user, set, changed).await?;
    tx.commit().await?;
    Ok(Ok(()))
}

#[component]
async fn set_screen(
    cx: &Cx,
    requested: Requested,
    error: Option<&'static str>,
) -> Result<impl View> {
    let targets = requested.set.targets;
    let set_type = targets.set_type();
    let reps = targets.reps();
    let (workout, planned, set) = requested.ids();
    let step =
        href!(step_target, workout_id: workout, planned_exercise_id: planned, planned_set_id: set)
            .resolve(cx);
    let to_type =
        href!(change_type, workout_id: workout, planned_exercise_id: planned, planned_set_id: set);
    let duplicate = href!(duplicate_set, workout_id: workout, planned_exercise_id: planned, planned_set_id: set);
    let delete =
        href!(delete_set, workout_id: workout, planned_exercise_id: planned, planned_set_id: set);
    let of_the_activation = set_type == SetType::MyoRep;
    Ok(view! {
        shell(
            title: set_title(requested.index),
            tab: Tab::Workouts,
            parent: Some(parent(cx, &requested.workout, &requested.planned)),
            <form method="post" action=(to_type)>
                option_grid(
                    label: "Set Type",
                    columns: OptionColumns::Four,
                    for option in SetType::ALL {
                        option_button(
                            selected: option == set_type,
                            attrs: attributes! { name="set_type" value=(option.key()) },
                            (option.label())
                        )
                    }
                )
            </form>
            section(
                title: if of_the_activation { "Activation reps" } else { "Reps" },
                columns(
                    target_stepper(label: "From", field: Field::RepsFrom, value: reps.from(), action: step.clone())
                    target_stepper(label: "To", field: Field::RepsTo, value: reps.to(), action: step.clone())
                )
                if let Some(error) = error {
                    alert(variant: AlertVariant::Destructive, attrs: attributes! { role="alert" }, (error))
                }
            )
            if set_type == SetType::ToFailure {
                note("A To Failure Set is always RPE 10.")
            } else {
                rpe_section(
                    title: if of_the_activation { "Activation RPE" } else { "RPE" },
                    current: targets.rpe(),
                    action: href!(change_rpe, workout_id: workout, planned_exercise_id: planned, planned_set_id: set)
                        .resolve(cx),
                )
            }
            if let Targets::Backoff { percent, .. } = targets {
                section(
                    title: "Load",
                    target_stepper(
                        label: "Percent of e1RM",
                        field: Field::BackoffPercent,
                        value: percent,
                        action: step.clone(),
                    )
                    note((reference_note(&requested)))
                )
            }
            if let Targets::MyoRep { mini_reps, mini_count, .. } = targets {
                section(
                    title: "Mini-sets",
                    columns(
                        target_stepper(label: "Reps each", field: Field::MiniReps, value: mini_reps, action: step.clone())
                        target_stepper(label: "How many", field: Field::MiniCount, value: mini_count, action: step.clone())
                    )
                )
            }
            columns(
                <form method="post" action=(duplicate)>
                    stack(
                        button(
                            variant: ButtonVariant::Outline,
                            attrs: attributes! { type="submit" },
                            "Duplicate set"
                        )
                    )
                </form>
                <form method="post" action=(delete)>
                    stack(
                        button(
                            variant: ButtonVariant::Outline,
                            attrs: attributes! { type="submit" },
                            "Delete set"
                        )
                    )
                </form>
            )
        )
    })
}

#[component]
async fn target_stepper(
    cx: &Cx,
    label: &'static str,
    field: Field,
    value: Option<NonZeroU8>,
    action: String,
) -> Result<impl View> {
    let unit = if field == Field::BackoffPercent {
        "%"
    } else {
        ""
    };
    let can_step = CanStep {
        down: value.is_some_and(|value| value > NonZeroU8::MIN),
        up: value.is_none_or(|value| value.get() < field.max()),
    };
    Ok(view! {
        stepper(
            label: label,
            value: value.map(|value| format!("{value}{unit}")),
            can_step: can_step,
            action: action,
            field: field.key(),
        )
    })
}

#[component]
async fn rpe_section(
    cx: &Cx,
    title: &'static str,
    current: Option<Rpe>,
    action: String,
) -> Result<impl View> {
    Ok(view! {
        section(
            title: title,
            <form method="post" action=(action)>
                option_grid(
                    label: title,
                    columns: OptionColumns::Five,
                    for rpe in Rpe::all() {
                        option_button(
                            selected: current == Some(rpe),
                            attrs: attributes! { name="rpe_x10" value=(rpe.tenths()) },
                            (rpe.to_string())
                        )
                    }
                    option_button(
                        selected: current.is_none(),
                        attrs: attributes! { name="rpe_x10" value="" },
                        "None"
                    )
                )
            </form>
        )
    })
}

fn reference_note(requested: &Requested) -> String {
    let sets: Vec<Targets> = requested
        .planned
        .sets
        .iter()
        .map(|set| set.targets)
        .collect();
    let reference = planned_set::backoff_reference(&sets, requested.index)
        .and_then(|index| Some((index, sets.get(index)?)));
    match reference {
        Some((index, targets)) => format!(
            "Worked out from {} ({}).",
            set_title(index),
            targets.set_type().label()
        ),
        None => {
            "There\u{2019}s no earlier set to work from, so no Load will be suggested.".to_owned()
        }
    }
}

impl Requested {
    fn href(&self, cx: &Cx) -> String {
        planned_set_href(cx, self.workout.id, self.planned.id, self.set.id)
    }

    fn ids(&self) -> (i64, i64, i64) {
        (
            self.workout.id.get(),
            self.planned.id.get(),
            self.set.id.get(),
        )
    }
}

async fn requested_set(cx: &Cx) -> Result<Requested> {
    let (workout, planned) = requested_planned_exercise(cx).await?;
    let id = PlannedSetId::new(*planned_set_id(cx)?);
    let found = planned
        .sets
        .iter()
        .copied()
        .enumerate()
        .find(|(_, set)| set.id == id);
    let (index, set) = found.ok_or_not_found()?;
    Ok(Requested {
        workout,
        planned,
        index,
        set,
    })
}

pub(crate) fn planned_set_href(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
    set: PlannedSetId,
) -> String {
    href!(
        planned_set_page,
        workout_id: workout.get(),
        planned_exercise_id: planned.get(),
        planned_set_id: set.get()
    )
    .resolve(cx)
}

pub(crate) fn remove_href(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
    set: PlannedSetId,
) -> String {
    href!(
        remove_set,
        workout_id: workout.get(),
        planned_exercise_id: planned.get(),
        planned_set_id: set.get()
    )
    .resolve(cx)
}

pub(crate) fn shift_href(
    cx: &Cx,
    workout: WorkoutId,
    planned: PlannedExerciseId,
    set: PlannedSetId,
) -> String {
    href!(
        shift_set,
        workout_id: workout.get(),
        planned_exercise_id: planned.get(),
        planned_set_id: set.get()
    )
    .resolve(cx)
}

pub(crate) fn row_id(set: PlannedSetId) -> String {
    format!("set-{}", set.get())
}
