use domain::{
    e1rm,
    history::{self, History},
    model::{Kg, LocalDateTime, SessionId, SetId, SetType, UserId},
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
    view::{Attributes, View, attributes, component, view},
};
use ui::{
    blocks::{
        edit_row::{Place, edit_row},
        history_lines::{LastTimeLine, history_lines},
        link_list::{LinkRowKind, link_list, link_row},
        set_box::{SetBoxText, add_set_box, set_box, set_box_grid},
        set_sheet::{
            SameAsLast, Saved, SetDraft, SetSheet, load_decimals, set_sheet, set_type_code,
            set_type_of_code,
        },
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
    app::_logged_in::exercises::exercise_id::exercise_href_back_to,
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
        set_type,
        target,
        load_step,
        load,
        load_decimals,
        reps,
        rpe,
        partial_reps,
        mini_sets,
        mini_set,
        estimate,
        edited,
        suggestion,
        suggested_load,
        best,
        same_as_last,
        field,
        fresh,
    } = sheet.clone();
    let id = session;
    let change_type = change_type_handler(cx, sheet.clone(), &version);
    Ok(view! {
        set_sheet(
            sheet: sheet,
            max_mini_sets: session::MAX_MINI_SETS,
            change_type: change_type,
            save: attributes! {
                @click=$(async |_e: Event| {
                    let saved = save_set(set.get(), load.get(), reps.get(), rpe.get(), partial_reps.get(), mini_sets.get(), mini_set.get()).await;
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
                    let saved = save_set(set.get(), load.get(), reps.get(), rpe.get(), partial_reps.get(), mini_sets.get(), mini_set.get()).await;
                    version.set(version.get() + 1i64);
                    if saved.next.is_some() {
                        let next = saved.next.unwrap();
                        set.set(next.set);
                        exercise.set(next.exercise);
                        number.set(next.number);
                        extra.set(next.extra);
                        set_type.set(next.set_type);
                        target.set(next.target);
                        load_step.set(next.load_step);
                        load.set(next.load);
                        load_decimals.set(next.load_decimals);
                        reps.set(next.reps);
                        rpe.set(next.rpe);
                        partial_reps.set(next.partial_reps);
                        mini_sets.set(next.mini_sets);
                        mini_set.set(-1i64);
                        estimate.set(next.estimate);
                        edited.set(false);
                        suggestion.set(next.suggestion);
                        suggested_load.set(next.suggested_load);
                        best.set(next.best);
                        same_as_last.set(next.same_as_last);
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

fn change_type_handler(cx: &Cx, sheet: SetSheet, version: &Signal<i64>) -> Attributes {
    let SetSheet {
        set,
        set_type,
        target,
        rpe,
        partial_reps,
        mini_sets,
        mini_set,
        estimate,
        suggestion,
        suggested_load,
        field,
        fresh,
        ..
    } = sheet;
    attributes! {
        @change=$(async |e: Event| {
            let changed = change_set_type(set.get(), e.target.value.clone()).await;
            set_type.set(changed.set_type);
            target.set(changed.target.clone());
            partial_reps.set(changed.partial_reps);
            mini_sets.set(changed.mini_sets.clone());
            mini_set.set(-1i64);
            if changed.set_type == 3i64 {
                rpe.set(0i64);
            }
            estimate.set(changed.estimate.clone());
            suggestion.set(changed.suggestion.clone());
            suggested_load.set(changed.suggested_load);
            field.set(0i64);
            fresh.set(true);
            version.set(version.get() + 1i64);
        })
    }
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
    let mut histories = Vec::with_capacity(count);
    if !editing {
        for exercise in &log.exercises {
            histories.push(history_of(cx, user, &log, exercise).await?);
        }
    }
    let back = session_href(cx, id);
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
                    for (exercise, past) in log.exercises.into_iter().zip(histories) {
                        exercise_boxes(
                            session: id,
                            exercise: exercise,
                            past: past,
                            back: back.clone(),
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
                past: History::default(),
                back: editing_href(cx, id),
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

fn logged_value(log: &Log, logged: LocalDateTime) -> String {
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
    past: History,
    back: String,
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
        set_type,
        target,
        load_step,
        load,
        load_decimals,
        reps,
        rpe,
        partial_reps,
        mini_sets,
        mini_set,
        estimate,
        edited,
        suggestion,
        suggested_load,
        best,
        same_as_last,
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
        .map(|(index, set)| (index + 1, set.clone(), draft(&exercise, index, set, &past)))
        .collect();
    Ok(view! {
        section(
            title: exercise.name.clone(),
            href: Some(exercise_href_back_to(cx, exercise.exercise, back)),
            action: swap,
            history_lines(
                last_time: last_time_line(&past, local_now(cx)),
                best: past.best.as_ref().map(history::describe_best),
            )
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
                                set_type.set(draft.set_type);
                                target.set(draft.target.clone());
                                load_step.set(draft.load_step);
                                load.set(draft.load);
                                load_decimals.set(draft.load_decimals);
                                reps.set(draft.reps);
                                rpe.set(draft.rpe);
                                partial_reps.set(draft.partial_reps);
                                mini_sets.set(draft.mini_sets.clone());
                                mini_set.set(-1i64);
                                estimate.set(draft.estimate.clone());
                                edited.set(false);
                                suggestion.set(draft.suggestion.clone());
                                suggested_load.set(draft.suggested_load);
                                best.set(draft.best.clone());
                                same_as_last.set(draft.same_as_last.clone());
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

#[expect(
    clippy::too_many_arguments,
    reason = "a procedure's arguments are what the browser sends: one per value of the draft"
)]
#[procedure("/rpc/save-set")]
pub(crate) async fn save_set(
    cx: &Cx,
    set: i64,
    load: i64,
    reps: i64,
    rpe: i64,
    partial_reps: i64,
    mini_sets: Vec<i64>,
    mini_set: i64,
) -> Result<Saved> {
    let user = require_user(cx).await?;
    let count = |value: i64| -> Result<Option<u16>> {
        if value == -1 {
            return Ok(None);
        }
        let value = u16::try_from(value).ok();
        Ok(Some(value.ok_or_bad_request("reps can't be negative")?))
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
    let mut mini_set_reps = Vec::with_capacity(mini_sets.len() + 1);
    for reps in mini_sets
        .into_iter()
        .chain((mini_set != -1).then_some(mini_set))
    {
        mini_set_reps.push(count(reps)?.ok_or_bad_request("reps can't be negative")?);
    }
    let draft = session::Sent {
        load_grams: (load != 0).then_some(load),
        reps: count(reps)?,
        rpe_tenths: rpe,
        partial_reps: count(partial_reps)?,
        mini_sets: mini_set_reps,
    };
    let done = session::done(draft).map_err(|error| {
        bad_request(match error {
            session::DoneError::Load => "a Load is above zero",
            session::DoneError::Reps | session::DoneError::PartialReps => "at most 999 reps",
            session::DoneError::Rpe => "RPE is from 6 to 10 in half steps",
            session::DoneError::MiniSets => "at most 12 Mini-sets of at most 999 reps",
        })
    })?;
    let filled_in = session::is_filled_in(&done);
    let set = SetId::new(set);
    let mut tx = db::write_tx(pool(cx)).await?;
    let saved = db::sets::save(&mut tx, user, set, done, local_now(cx)).await?;
    tx.commit().await?;
    let session = saved.ok_or_not_found()?;
    let log = db::sessions::log(pool(cx), user, session)
        .await?
        .ok_or_not_found()?;
    let ask_to_start = log.session.status == Status::NotStarted && filled_in;
    let next = match session::next_set(&log, set) {
        Some(next) => draft_of(cx, user, &log, next).await?,
        None => None,
    };
    Ok(Saved { ask_to_start, next })
}

#[procedure("/rpc/set-type")]
pub(crate) async fn change_set_type(cx: &Cx, set: i64, set_type: String) -> Result<SetDraft> {
    let user = require_user(cx).await?;
    let set_type = set_type_of_code(&set_type).ok_or_bad_request("not a Set Type")?;
    let set = SetId::new(set);
    let mut tx = db::write_tx(pool(cx)).await?;
    let changed = db::sets::change_type(&mut tx, user, set, set_type).await?;
    tx.commit().await?;
    let session = changed.ok_or_not_found()?;
    let log = db::sessions::log(pool(cx), user, session)
        .await?
        .ok_or_not_found()?;
    Ok(draft_of(cx, user, &log, set).await?.ok_or_not_found()?)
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

async fn finish(cx: &Cx, id: SessionId, at: LocalDateTime) -> Result<SeeOther> {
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
    let done = &set.done;
    let text = match (done.load, done.reps) {
        (Some(load), Some(reps)) => Some(format!("{load}×{reps}")),
        (None, Some(reps)) => Some(format!("{reps} reps")),
        (Some(load), None) => Some(load.to_string()),
        (None, None) => None,
    };
    let target = match set.targets.set_type() {
        SetType::Straight => target_text(set.targets),
        SetType::Backoff | SetType::MyoRep | SetType::ToFailure => {
            Some(planned_set::describe_with_type(set.targets))
        }
    };
    let filled_in = session::is_filled_in(done);
    SetBoxText {
        target,
        done: text,
        rpe: done.reps.and(done.rpe).map(|rpe| format!("@{rpe}")),
        beyond: filled_in.then(|| session::beyond_full_reps(done)).flatten(),
        estimate: estimate(set),
    }
}

fn estimate(set: &Set) -> Option<String> {
    session::e1rm(set).map(e1rm::approximately)
}

fn box_label(number: usize, set: &Set) -> String {
    let done = &set.done;
    let rpe = done.rpe.map_or_else(String::new, |rpe| format!(" @{rpe}"));
    let beyond = match (done.partial_reps, done.mini_sets.as_slice()) {
        (Some(partial_reps), _) => format!(" + {partial_reps} partial reps"),
        (None, []) => String::new(),
        (None, mini_sets) => {
            let listed: Vec<String> = mini_sets.iter().map(u16::to_string).collect();
            format!(" + {}", listed.join(", "))
        }
    };
    let what = match (done.load, done.reps) {
        (Some(load), Some(reps)) => format!("{load} kg × {reps}{rpe}{beyond}"),
        (None, Some(reps)) => format!("{reps} reps{rpe}{beyond}"),
        (Some(load), None) => format!("{load} kg, empty"),
        (None, None) => "empty".to_owned(),
    };
    let extra = set.is_extra.then_some("Extra");
    let set_type = match set.targets.set_type() {
        SetType::Straight => None,
        set_type @ (SetType::Backoff | SetType::MyoRep | SetType::ToFailure) => {
            Some(set_type.label())
        }
    };
    let set = format!("Set {number}");
    let name: Vec<&str> = [Some(set.as_str()), extra, set_type]
        .into_iter()
        .flatten()
        .collect();
    format!("{}: {what}", name.join(", "))
}

fn draft(exercise: &SessionExercise, index: usize, set: &Set, past: &History) -> SetDraft {
    let load = set.done.load.map_or(0, Kg::grams);
    let suggestion = session::backoff_suggestion(exercise, index);
    SetDraft {
        set: set.id.get(),
        exercise: exercise.name.clone(),
        number: i64::try_from(index + 1).unwrap_or(i64::MAX),
        extra: set.is_extra,
        set_type: set_type_code(set.targets.set_type()),
        target: target_text(set.targets).unwrap_or_default(),
        load_step: exercise.load_step.unwrap_or(e1rm::NO_LOAD_STEP).grams(),
        load,
        load_decimals: load_decimals(load),
        reps: set.done.reps.map_or(-1, i64::from),
        rpe: set.done.rpe.map_or(0, |rpe| i64::from(rpe.tenths())),
        partial_reps: set.done.partial_reps.map_or(-1, i64::from),
        mini_sets: set
            .done
            .mini_sets
            .iter()
            .map(|reps| i64::from(*reps))
            .collect(),
        estimate: estimate(set).unwrap_or_default(),
        suggestion: suggestion.map_or_else(String::new, |found| {
            format!(
                "Suggested {} kg ({}% of {})",
                found.load,
                found.percent,
                e1rm::approximately(found.of)
            )
        }),
        suggested_load: suggestion.map_or(0, |found| found.load.grams()),
        best: past
            .best
            .as_ref()
            .map_or_else(String::new, history::describe_best),
        same_as_last: same_as_last(past, index),
    }
}

fn last_time_line(past: &History, now: LocalDateTime) -> Option<LastTimeLine> {
    let found = past.last_time.as_ref()?;
    Some(LastTimeLine {
        when: history::describe_when(found, now),
        sets: found
            .sets
            .iter()
            .map(|set| history::describe_set(&set.done))
            .collect(),
    })
}

fn same_as_last(past: &History, index: usize) -> SameAsLast {
    let Some(last) = history::same_as_last(past.last_time.as_ref(), index) else {
        return SameAsLast::NONE;
    };
    let done = &last.done;
    SameAsLast {
        text: history::describe_set(done),
        load: done.load.map_or(0, Kg::grams),
        reps: done.reps.map_or(-1, i64::from),
        rpe: done.rpe.map_or(0, |rpe| i64::from(rpe.tenths())),
        partial_reps: done.partial_reps.map_or(-1, i64::from),
        mini_sets: done.mini_sets.iter().map(|reps| i64::from(*reps)).collect(),
    }
}

async fn draft_of(cx: &Cx, user: UserId, log: &Log, set: SetId) -> Result<Option<SetDraft>> {
    let found = log.exercises.iter().find_map(|exercise| {
        let (index, found) = exercise
            .sets
            .iter()
            .enumerate()
            .find(|(_, found)| found.id == set)?;
        Some((exercise, index, found))
    });
    let Some((exercise, index, found)) = found else {
        return Ok(None);
    };
    let past = history_of(cx, user, log, exercise).await?;
    Ok(Some(draft(exercise, index, found, &past)))
}

async fn history_of(
    cx: &Cx,
    user: UserId,
    log: &Log,
    exercise: &SessionExercise,
) -> Result<History> {
    if is_finished(log) {
        return Ok(History::default());
    }
    let last_time = db::history::last_time(pool(cx), user, exercise.id).await?;
    let sets = db::history::best_candidates(pool(cx), user, exercise.exercise).await?;
    Ok(history::of(exercise, last_time, &sets))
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
