use db::sessions::Begun;
use domain::{
    model::WorkoutId,
    planned_set,
    workout::{Direction, Plan, PlannedExercise, Workout},
};
use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, module_param, page, query_params, route,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{
        edit_row::{Place, edit_row},
        link_list::{LinkRowKind, link_list, link_row},
    },
    components::{
        alert::{alert, alert_description, alert_title},
        button::{ButtonSize, ButtonVariant, button},
    },
    layout::{
        Gap,
        section::{SectionAction, section},
        stack::stack,
    },
    shell::Tab,
    text::note,
};

use crate::{
    app::_logged_in::sessions::session_id::session_href,
    auth::{clock, require_user},
    pool,
    shell::{Parent, shell},
};

pub(crate) mod archive;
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
    let user = require_user(cx).await?;
    let Plan { workout, exercises } = requested_plan(cx).await?;
    let id = workout.id.get();
    let editing = EditQuery::is_on(cx);
    let unfinished = db::sessions::unfinished(pool(cx), user).await?.is_some();
    let followed = db::workouts::followed(pool(cx), user, workout.id).await?;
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
            if workout.archived {
                archived_notice(workout: workout.clone())
            }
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
            if !editing && !workout.archived {
                begin_form(workout: workout.id, unfinished: unfinished)
            }
            if !editing {
                link_list(
                    if followed && !workout.archived {
                        link_row(
                            label: "Archive Workout",
                            href: href!(archive::archive_workout_page, workout_id: id).resolve(cx),
                        )
                    }
                    if !followed {
                        link_row(
                            label: "Delete Workout",
                            href: href!(delete::delete_workout_page, workout_id: id).resolve(cx),
                        )
                    }
                )
            }
        )
    })
}

#[component]
async fn archived_notice(cx: &Cx, workout: Workout) -> Result<impl View> {
    let unarchive = href!(unarchive_workout, workout_id: workout.id.get()).resolve(cx);
    Ok(view! {
        alert(
            stack(
                stack(
                    gap: Gap::Xs,
                    alert_title((format!("\u{201c}{}\u{201d} is archived", workout.name)))
                    alert_description("It can\u{2019}t be begun or be another Workout\u{2019}s next, but its Sessions keep it.")
                )
                <form method="post" action=(unarchive)>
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

#[component]
async fn begin_form(cx: &Cx, workout: WorkoutId, unfinished: bool) -> Result<impl View> {
    Ok(view! {
        <form method="post" action=(begin_href(cx, workout))>
            stack(
                button(
                    size: ButtonSize::Lg,
                    attrs: attributes! { type="submit" disabled=(unfinished) },
                    "Begin"
                )
                note(
                    if unfinished {
                        "Finish your unfinished Session first: only one can be unfinished."
                    } else {
                        "Begin makes a Session from this plan. Press Start in it when you get to the gym."
                    }
                )
            )
        </form>
    })
}

#[route(POST "./begin")]
async fn begin_workout(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let id = WorkoutId::new(*workout_id(cx)?);
    let mut tx = db::write_tx(pool(cx)).await?;
    let begun = db::sessions::begin(&mut tx, user, id, clock(cx).now()).await?;
    tx.commit().await?;
    match begun {
        Begun::Created { session, .. } | Begun::AlreadyUnfinished(session) => {
            Ok(see_other(session_href(cx, session)))
        }
        Begun::NotFound => Err(not_found().into()),
    }
}

#[route(POST "./unarchive")]
async fn unarchive_workout(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let id = WorkoutId::new(*workout_id(cx)?);
    let mut tx = db::write_tx(pool(cx)).await?;
    let found = db::workouts::unarchive(&mut tx, user, id).await?;
    tx.commit().await?;
    if !found {
        return Err(not_found().into());
    }
    Ok(see_other(workout_href(cx, id)))
}

pub(crate) fn begin_href(cx: &Cx, id: WorkoutId) -> String {
    href!(begin_workout, workout_id: id.get()).resolve(cx)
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

pub(crate) fn set_summary(planned: &PlannedExercise) -> Vec<String> {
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
