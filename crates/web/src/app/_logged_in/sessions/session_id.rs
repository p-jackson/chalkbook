use domain::{
    model::{Kg, SessionId, SetId},
    planned_set::{self, Targets},
    session::{self, Log, SessionExercise, Set, Status, Summary},
};
use serde::Serialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{RouterErrorExt as _, SeeOther, bad_request, not_found, see_other},
        href, module_param, page, query_params, route,
    },
    runtime::{Event, Signal, procedure, shard, signal},
    view::{View, attributes, component, view},
};
use ui::{
    blocks::{
        edit_row::{Place, edit_row},
        link_list::{LinkRowKind, link_list, link_row},
        set_box::{SetBoxText, add_set_box, set_box, set_box_grid},
        set_sheet::{Saved, SetDraft, SetSheet, load_decimals, set_sheet},
        start_prompt::start_prompt,
    },
    components::{
        alert::{AlertVariant, alert},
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
    auth::require_user,
    local_time::{self, local_now},
    pool,
    shell::{Parent, shell},
};

pub(crate) mod delete;
pub(crate) mod exercises;
pub(crate) mod sets;
pub(crate) mod times;

use exercises::session_exercise_id;

module_param!(pub(crate) session_id: i64 else not_found);

const NO_LOAD_STEP_GRAMS: i64 = 500;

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

#[page]
async fn session_page(cx: &Cx) -> Result<impl View> {
    let log = requested_log(cx).await?;
    let id = log.session.id;
    let finished = is_finished(&log);
    let editing = EditQuery::is_on(cx);
    let sheet = SetSheet::new(cx);
    let version = signal(cx, || 0i64);
    let parent = finished.then(|| Parent {
        href: href!(super::sessions_page).resolve(cx),
        title: "Sessions".to_owned(),
    });
    Ok(view! {
        shell(
            title: log.session.name.clone(),
            tab: tab(&log),
            parent: parent,
            session: Some(id),
            session_overview(
                session: id.get(),
                editing: editing,
                version: $(version.get()),
                refresh: version.clone(),
                sheet: sheet.clone(),
            )
            if !finished || editing {
                set_entry(session: id, sheet: sheet, version: version)
            }
        )
    })
}

#[component]
async fn set_entry(
    cx: &Cx,
    session: SessionId,
    sheet: SetSheet,
    version: Signal<i64>,
) -> Result<impl View> {
    let prompt = signal(cx, || false);
    let dismissed = signal(cx, || false);
    let SetSheet {
        open,
        set,
        exercise,
        number,
        extra,
        target,
        load_step,
        load,
        load_decimals,
        reps,
        rpe,
        field,
        fresh,
    } = sheet.clone();
    let id = session;
    Ok(view! {
        set_sheet(
            sheet: sheet,
            save: attributes! {
                @click=$(async |_e: Event| {
                    let saved = save_set(set.get(), load.get(), reps.get(), rpe.get()).await;
                    open.set(false);
                    version.set(version.get() + 1i64);
                    if saved.ask_to_start {
                        if !dismissed.get() {
                            prompt.set(true);
                        }
                    }
                })
            },
            save_next: attributes! {
                @click=$(async |_e: Event| {
                    let saved = save_set(set.get(), load.get(), reps.get(), rpe.get()).await;
                    version.set(version.get() + 1i64);
                    if saved.next.is_some() {
                        let next = saved.next.unwrap();
                        set.set(next.set);
                        exercise.set(next.exercise);
                        number.set(next.number);
                        extra.set(next.extra);
                        target.set(next.target);
                        load_step.set(next.load_step);
                        load.set(next.load);
                        load_decimals.set(next.load_decimals);
                        reps.set(next.reps);
                        rpe.set(next.rpe);
                        field.set(0i64);
                        fresh.set(true);
                    } else {
                        open.set(false);
                    }
                    if saved.ask_to_start {
                        if !dismissed.get() {
                            prompt.set(true);
                        }
                    }
                })
            },
        )
        start_prompt(
            open: $(prompt.get()),
            start: href!(start_session, session_id: id.get()).resolve(cx),
            dismiss: attributes! {
                @click=$(|_e: Event| {
                    prompt.set(false);
                    dismissed.set(true);
                })
            },
        )
    })
}

#[shard("/shards/session-overview")]
pub(crate) async fn session_overview(
    cx: &Cx,
    session: i64,
    editing: bool,
    version: i64,
    refresh: Signal<i64>,
    sheet: SetSheet,
) -> Result<impl View> {
    let user = require_user(cx).await?;
    let log = db::sessions::log(pool(cx), user, SessionId::new(session))
        .await?
        .ok_or_not_found()?;
    let id = log.session.id;
    let unfinished = !is_finished(&log);
    let summary = summary(&log);
    let left_open = session::left_open(&summary, local_now(cx));
    let can_finish = summary.filled_in > 0;
    let status = status_line(&summary, cx);
    let editable = unfinished || editing;
    let edit = (!unfinished || !log.exercises.is_empty()).then(|| {
        let (label, edit_href) = if editing {
            ("Done", session_href(cx, id))
        } else {
            ("Edit", editing_href(cx, id))
        };
        SectionAction {
            label: label.to_owned(),
            href: edit_href,
        }
    });
    let count = log.exercises.len();
    Ok(view! {
            stack(
                gap: Gap::Lg,
                <span hidden=(true) data-version=(version)></span>
                note((status))
                if let Some(at) = left_open {
                    alert(
                        variant: AlertVariant::Neutral,
                        attrs: attributes! { role="status" },
                        (format!(
                            "This Session looks left open. Its last set was at {}.",
                            session::time_of_day(at),
                        ))
                        <form method="post" action=(href!(finish_at_last_set, session_id: id.get()).resolve(cx))>
                            button(
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                attrs: attributes! { type="submit" },
                                (format!("Finish at {}", session::time_of_day(at)))
                            )
                        </form>
                    )
                }
                if log.session.status == Status::NotStarted {
                    <form method="post" action=(href!(start_session, session_id: id.get()).resolve(cx))>
                        stack(
                            button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Start")
                        )
                    </form>
                }
                if editing && !unfinished {
                    finished_editor(log: log.clone(), sheet: sheet.clone(), refresh: refresh.clone())
                } else if editing {
                    section(
                        title: "Exercises",
                        action: edit,
                        link_list(
                            for (index, exercise) in log.exercises.iter().enumerate() {
                                edit_row(
                                    id: session_exercise_id::row_id(exercise.id),
                                    place: Place::of(index, count),
                                    remove: session_exercise_id::remove_href(cx, id, exercise.id),
                                    shift: session_exercise_id::shift_href(cx, id, exercise.id),
                                    detail: vec![sets_summary(exercise)],
                                    label: exercise.name.clone(),
                                )
                            }
                        )
                    )
                } else {
                    if let Some(edit) = edit {
                        section(
                            title: "Exercises",
                            action: Some(edit),
                            if unfinished {
                                note("Tap a box to fill in that set.")
                            }
                        )
                    }
                    for exercise in log.exercises {
                        exercise_boxes(
                            session: id,
                            exercise: exercise,
                            editable: editable,
                            sheet: sheet.clone(),
                            refresh: refresh.clone(),
                        )
                    }
                    if unfinished {
                        link_list(
                            link_row(
                                label: "Add exercise",
                                href: href!(exercises::new::add_exercise_page, session_id: id.get()).resolve(cx),
                                kind: LinkRowKind::Add,
                            )
                        )
                        <form method="post" action=(href!(finish_session, session_id: id.get()).resolve(cx))>
                            stack(
                                gap: Gap::Sm,
                                button(
                                    variant: ButtonVariant::Outline,
                                    size: ButtonSize::Lg,
                                    attrs: attributes! { type="submit" disabled=(!can_finish) },
                                    "Finish Session"
                                )
                                note(
                                    if can_finish {
                                        "Empty sets are dropped when you finish."
                                    } else {
                                        "Fill in a set to finish."
                                    }
                                )
                            )
                        </form>
                    }
                    link_list(
                        link_row(
                            label: "Delete Session",
                            href: href!(delete::delete_session_page, session_id: id.get()).resolve(cx),
                        )
                    )
                }
            )
    })
}

#[component]
async fn finished_editor(
    cx: &Cx,
    log: Log,
    sheet: SetSheet,
    refresh: Signal<i64>,
) -> Result<impl View> {
    let id = log.session.id;
    let count = log.exercises.len();
    let times = match log.session.status {
        Status::Finished { started, ended } => Some(local_time::span(started, ended)),
        Status::NotStarted | Status::InProgress { .. } => None,
    };
    let filled_in: Vec<(String, String, String)> = log
        .exercises
        .iter()
        .flat_map(|exercise| {
            exercise.sets.iter().enumerate().filter_map(|(index, set)| {
                let logged = set.logged?;
                Some((
                    sets::set_title(exercise, index),
                    sets::set_href(cx, id, set.id),
                    logged_value(&log, logged),
                ))
            })
        })
        .collect();
    Ok(view! {
        link_list(
            link_row(
                label: "Times",
                href: href!(times::times_page, session_id: id.get()).resolve(cx),
                value: times,
            )
        )
        section(
            title: "Exercises",
            action: Some(SectionAction {
                label: "Done".to_owned(),
                href: session_href(cx, id),
            }),
            if count > 0 {
                link_list(
                    for (index, exercise) in log.exercises.iter().enumerate() {
                        edit_row(
                            id: session_exercise_id::row_id(exercise.id),
                            place: Place::of(index, count),
                            remove: session_exercise_id::remove_href(cx, id, exercise.id),
                            shift: session_exercise_id::shift_href(cx, id, exercise.id),
                            detail: vec![sets_summary(exercise)],
                            label: exercise.name.clone(),
                        )
                    }
                )
            }
            note("Changes save as you go. Tap a box to change that set.")
        )
        for exercise in log.exercises.clone() {
            exercise_boxes(
                session: id,
                exercise: exercise,
                editable: true,
                sheet: sheet.clone(),
                refresh: refresh.clone(),
            )
        }
        link_list(
            link_row(
                label: "Add exercise",
                href: href!(exercises::new::add_exercise_page, session_id: id.get()).resolve(cx),
                kind: LinkRowKind::Add,
            )
        )
        if !filled_in.is_empty() {
            section(
                title: "When each set was done",
                link_list(
                    for (label, href, value) in filled_in {
                        link_row(label: label, href: href, value: Some(value))
                    }
                )
            )
        }
    })
}

fn logged_value(log: &Log, logged: domain::model::LocalDateTime) -> String {
    let same_day = match log.session.status {
        Status::InProgress { started } | Status::Finished { started, .. } => {
            session::day(started) == session::day(logged)
        }
        Status::NotStarted => false,
    };
    if same_day {
        session::time_of_day(logged)
    } else {
        format!("{} {}", session::day(logged), session::time_of_day(logged))
    }
}

#[component]
async fn exercise_boxes(
    cx: &Cx,
    session: SessionId,
    exercise: SessionExercise,
    editable: bool,
    sheet: SetSheet,
    refresh: Signal<i64>,
) -> Result<impl View> {
    let SetSheet {
        open,
        set,
        exercise: exercise_name,
        number,
        extra,
        target,
        load_step,
        load,
        load_decimals,
        reps,
        rpe,
        field,
        fresh,
    } = sheet;
    let swap = editable.then(|| SectionAction {
        label: "Swap".to_owned(),
        href: session_exercise_id::swap::swap_href(cx, session, exercise.id),
    });
    let add_label = format!("Add a set of {}", exercise.name);
    let session_exercise = exercise.id.get();
    let drafts: Vec<(usize, Set, SetDraft)> = exercise
        .sets
        .iter()
        .enumerate()
        .map(|(index, set)| (index + 1, *set, draft(&exercise, index, set)))
        .collect();
    Ok(view! {
        section(
            title: exercise.name.clone(),
            action: swap,
            set_box_grid(
                for (place, done, draft) in drafts {
                    set_box(
                        number: place,
                        text: box_text(&done),
                        filled_in: session::is_filled_in(&done.done),
                        extra: done.is_extra,
                        attrs: attributes! {
                            aria-label=(box_label(place, &done))
                            disabled=(!editable)
                            @click=$(|_e: Event| {
                                set.set(draft.set);
                                exercise_name.set(draft.exercise.clone());
                                number.set(draft.number);
                                extra.set(draft.extra);
                                target.set(draft.target.clone());
                                load_step.set(draft.load_step);
                                load.set(draft.load);
                                load_decimals.set(draft.load_decimals);
                                reps.set(draft.reps);
                                rpe.set(draft.rpe);
                                field.set(0i64);
                                fresh.set(true);
                                open.set(true);
                            })
                        },
                    )
                }
                if editable {
                    add_set_box(attrs: attributes! {
                        type="button"
                        aria-label=(add_label)
                        @click=$(async |_e: Event| {
                            add_session_set(session_exercise).await;
                            open.set(false);
                            refresh.set(refresh.get() + 1i64);
                        })
                    })
                }
            )
        )
    })
}

#[procedure("/rpc/save-set")]
pub(crate) async fn save_set(cx: &Cx, set: i64, load: i64, reps: i64, rpe: i64) -> Result<Saved> {
    let user = require_user(cx).await?;
    let load = (load != 0).then_some(load);
    let reps = if reps == -1 {
        None
    } else {
        Some(
            u16::try_from(reps)
                .ok()
                .ok_or_bad_request("reps can't be negative")?,
        )
    };
    let rpe = if rpe == 0 {
        None
    } else {
        Some(
            u8::try_from(rpe)
                .ok()
                .ok_or_bad_request("RPE is from 6 to 10 in half steps")?,
        )
    };
    let done = session::done(load, reps, rpe).map_err(|error| {
        bad_request(match error {
            session::DoneError::Load => "a Load is above zero",
            session::DoneError::Reps => "at most 999 reps",
            session::DoneError::Rpe => "RPE is from 6 to 10 in half steps",
        })
    })?;
    let set = SetId::new(set);
    let mut tx = db::write_tx(pool(cx)).await?;
    let saved = db::sets::save(&mut tx, user, set, done, local_now(cx)).await?;
    tx.commit().await?;
    let session = saved.ok_or_not_found()?;
    let log = db::sessions::log(pool(cx), user, session)
        .await?
        .ok_or_not_found()?;
    let ask_to_start = log.session.status == Status::NotStarted && session::is_filled_in(&done);
    let next = session::next_set(&log, set).and_then(|next| draft_of(&log, next));
    Ok(Saved { ask_to_start, next })
}

#[procedure("/rpc/add-set")]
pub(crate) async fn add_session_set(cx: &Cx, session_exercise: i64) -> Result<bool> {
    let user = require_user(cx).await?;
    let session_exercise = domain::model::SessionExerciseId::new(session_exercise);
    let mut tx = db::write_tx(pool(cx)).await?;
    let added = db::sets::add(&mut tx, user, session_exercise).await?;
    tx.commit().await?;
    added.ok_or_not_found()?;
    Ok(true)
}

#[route(POST "./start")]
async fn start_session(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let id = SessionId::new(*session_id(cx)?);
    let mut tx = db::write_tx(pool(cx)).await?;
    let started = db::sessions::start(&mut tx, user, id, local_now(cx)).await?;
    tx.commit().await?;
    if !started {
        return Err(not_found().into());
    }
    Ok(see_other(session_href(cx, id)))
}

#[route(POST "./finish")]
async fn finish_session(cx: &Cx) -> Result<SeeOther> {
    let id = SessionId::new(*session_id(cx)?);
    finish(cx, id, local_now(cx)).await
}

#[route(POST "./finish-at-last-set")]
async fn finish_at_last_set(cx: &Cx) -> Result<SeeOther> {
    let log = requested_log(cx).await?;
    let at = session::left_open(&summary(&log), local_now(cx))
        .ok_or_bad_request("this Session isn't left open")?;
    finish(cx, log.session.id, at).await
}

async fn finish(cx: &Cx, id: SessionId, at: domain::model::LocalDateTime) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let finished = db::sessions::finish(&mut tx, user, id, at).await?;
    tx.commit().await?;
    match finished {
        db::sessions::Finished::Finished => Ok(see_other(session_href(cx, id))),
        db::sessions::Finished::NothingFilledIn => {
            Err(bad_request("fill in a set before finishing").into())
        }
        db::sessions::Finished::NotFound => Err(not_found().into()),
    }
}

fn summary(log: &Log) -> Summary {
    let sets = log.exercises.iter().flat_map(|exercise| &exercise.sets);
    let filled_in = sets.clone().filter(|set| session::is_filled_in(&set.done));
    Summary {
        session: log.session.clone(),
        filled_in: u32::try_from(filled_in.clone().count()).unwrap_or(u32::MAX),
        sets: u32::try_from(sets.count()).unwrap_or(u32::MAX),
        last_logged: filled_in.filter_map(|set| set.logged).max(),
    }
}

fn status_line(summary: &Summary, cx: &Cx) -> String {
    let sets = local_time::sets_done(summary);
    match summary.session.status {
        Status::NotStarted => format!("Not started · {sets}"),
        Status::InProgress { started } => {
            format!("Started {} · {sets}", session::time_of_day(started))
        }
        Status::Finished { started, ended } => format!(
            "Finished {} · {} · {} sets",
            local_time::progress(summary, local_now(cx)),
            session::elapsed(started, ended),
            summary.filled_in,
        ),
    }
}

fn sets_summary(exercise: &SessionExercise) -> String {
    let filled_in = exercise
        .sets
        .iter()
        .filter(|set| session::is_filled_in(&set.done))
        .count();
    format!("{filled_in}/{} sets", exercise.sets.len())
}

fn target_text(targets: Targets) -> Option<String> {
    (targets != Targets::EMPTY)
        .then(|| planned_set::describe(targets))
        .flatten()
}

fn box_text(set: &Set) -> SetBoxText {
    let done = set.done;
    let text = match (done.load, done.reps) {
        (Some(load), Some(reps)) => Some(format!("{load}×{reps}")),
        (None, Some(reps)) => Some(format!("{reps} reps")),
        (Some(load), None) => Some(load.to_string()),
        (None, None) => None,
    };
    SetBoxText {
        target: target_text(set.targets),
        done: text,
        rpe: done.reps.and(done.rpe).map(|rpe| format!("@{rpe}")),
    }
}

fn box_label(number: usize, set: &Set) -> String {
    let done = set.done;
    let rpe = done.rpe.map_or_else(String::new, |rpe| format!(" @{rpe}"));
    let what = match (done.load, done.reps) {
        (Some(load), Some(reps)) => format!("{load} kg × {reps}{rpe}"),
        (None, Some(reps)) => format!("{reps} reps{rpe}"),
        (Some(load), None) => format!("{load} kg, empty"),
        (None, None) => "empty".to_owned(),
    };
    format!("Set {number}: {what}")
}

fn draft(exercise: &SessionExercise, index: usize, set: &Set) -> SetDraft {
    let load = set.done.load.map_or(0, Kg::grams);
    SetDraft {
        set: set.id.get(),
        exercise: exercise.name.clone(),
        number: i64::try_from(index + 1).unwrap_or(i64::MAX),
        extra: set.is_extra,
        target: target_text(set.targets).unwrap_or_default(),
        load_step: exercise.load_step.map_or(NO_LOAD_STEP_GRAMS, Kg::grams),
        load,
        load_decimals: load_decimals(load),
        reps: set.done.reps.map_or(-1, i64::from),
        rpe: set.done.rpe.map_or(0, |rpe| i64::from(rpe.tenths())),
    }
}

fn draft_of(log: &Log, set: SetId) -> Option<SetDraft> {
    log.exercises.iter().find_map(|exercise| {
        let (index, found) = exercise
            .sets
            .iter()
            .enumerate()
            .find(|(_, found)| found.id == set)?;
        Some(draft(exercise, index, found))
    })
}

pub(crate) fn is_finished(log: &Log) -> bool {
    matches!(log.session.status, Status::Finished { .. })
}

pub(crate) fn tab(log: &Log) -> Tab {
    if is_finished(log) {
        Tab::Sessions
    } else {
        Tab::Today
    }
}

pub(crate) fn after_change_href(cx: &Cx, log: &Log) -> String {
    if is_finished(log) {
        editing_href(cx, log.session.id)
    } else {
        session_href(cx, log.session.id)
    }
}

pub(crate) async fn requested_finished_log(cx: &Cx) -> Result<Log> {
    let log = requested_log(cx).await?;
    if !is_finished(&log) {
        return Err(not_found().into());
    }
    Ok(log)
}

pub(crate) fn session_href(cx: &Cx, id: SessionId) -> String {
    href!(session_page, session_id: id.get()).resolve(cx)
}

pub(crate) fn editing_href(cx: &Cx, id: SessionId) -> String {
    href!(session_page, session_id: id.get())
        .query(EditQuery::ON)
        .resolve(cx)
}

pub(crate) fn editing_row_href(cx: &Cx, id: SessionId, row: String) -> String {
    href!(session_page, session_id: id.get())
        .query(EditQuery::ON)
        .fragment(row)
        .resolve(cx)
}

pub(crate) fn parent(cx: &Cx, log: &Log) -> Parent {
    Parent {
        href: session_href(cx, log.session.id),
        title: log.session.name.clone(),
    }
}

pub(crate) async fn requested_log(cx: &Cx) -> Result<Log> {
    let user = require_user(cx).await?;
    let id = SessionId::new(*session_id(cx)?);
    let log = db::sessions::log(pool(cx), user, id).await?;
    Ok(log.ok_or_not_found()?)
}
