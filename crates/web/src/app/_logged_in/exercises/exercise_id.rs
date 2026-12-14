use db::exercises::{Removed, Updated};
use domain::{
    exercise::Exercise,
    history,
    model::{ExerciseId, LocalDateTime},
    progress::{self, BestMeasure, PastSession, Point, RANGES, Range},
    session,
};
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
    blocks::{
        link_list::{link_list, link_row},
        range_links::{RangeLink, range_links},
        session_chart::{ChartMarks, ChartPoint, session_chart},
    },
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
    app::_logged_in::progress::progress_page,
    app::_logged_in::sessions::session_id::session_href,
    auth::{self, require_user},
    local_time, pool,
    shell::{back_override, shell},
};

module_param!(pub(crate) exercise_id: i64 else not_found);

#[query_params]
#[derive(Serialize)]
struct ExerciseQuery {
    back: Option<String>,
    saved: Option<bool>,
    range: Option<String>,
}

impl ExerciseQuery {
    fn keeping_back(cx: &Cx) -> Self {
        Self {
            back: back_override(cx).map(str::to_owned),
            saved: None,
            range: None,
        }
    }
}

fn requested_range(cx: &Cx) -> Range {
    let query = query_params::<ExerciseQuery>(cx).ok();
    progress::parse_range(query.as_ref().and_then(|query| query.range.as_deref()))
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
        Removed::Deleted | Removed::Archived => Ok(see_other(href!(progress_page).resolve(cx))),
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
        range: None,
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
            exercise_history(exercise: exercise.id)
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

#[component]
async fn exercise_history(cx: &Cx, exercise: ExerciseId) -> Result<impl View> {
    let user = require_user(cx).await?;
    let past = db::history::past_sessions(pool(cx), user, exercise).await?;
    let now = local_time::local_now(cx);
    let range = requested_range(cx);
    let charts = progress::charts(&past, range, now);
    let links: Vec<RangeLink> = RANGES
        .into_iter()
        .map(|choice| RangeLink {
            label: progress::range_label(choice).to_owned(),
            href: range_href(cx, exercise, choice),
            current: choice == range,
        })
        .collect();
    let best_title = match charts.best_measure {
        BestMeasure::E1rm => "Best \u{2248}e1RM",
        BestMeasure::MostReps => "Most reps",
    };
    let best = chart_points(&charts.best, now);
    let volume_load = charts.volume_load.map(|points| chart_points(&points, now));
    let recent: Vec<PastSession> = past.into_iter().take(progress::RECENT_SESSIONS).collect();
    Ok(view! {
        if recent.is_empty() {
            section(title: "History", note("No Sessions yet"))
        } else {
            section(
                title: "History",
                gap: Gap::Lg,
                range_links(label: "Range", links: links)
                session_chart(title: best_title, marks: ChartMarks::Points, points: best)
                if let Some(volume_load) = volume_load {
                    session_chart(
                        title: "Volume Load (kg)",
                        marks: ChartMarks::Bars,
                        points: volume_load,
                    )
                }
            )
            section(
                title: "Recent Sessions",
                link_list(
                    for past in recent {
                        link_row(
                            label: format!(
                                "{} \u{b7} {}",
                                session::short_date(past.started, now),
                                past.source
                            ),
                            href: session_href(cx, past.id),
                            detail: past
                                .sets
                                .iter()
                                .map(|set| history::describe_set(&set.done))
                                .collect::<Vec<_>>(),
                        )
                    }
                )
            )
        }
    })
}

fn chart_points(points: &[Point], now: LocalDateTime) -> Vec<ChartPoint> {
    points
        .iter()
        .map(|point| {
            let date = session::short_date(point.started, now);
            let (value, text, described) = match &point.value {
                Some(value) => (
                    Some(value.amount),
                    value.text.clone(),
                    value.described.clone(),
                ),
                None => (None, String::new(), String::new()),
            };
            ChartPoint {
                title: format!("{date} \u{b7} {}: {described}", point.source),
                date,
                value,
                text,
            }
        })
        .collect()
}

fn range_href(cx: &Cx, exercise: ExerciseId, range: Range) -> String {
    let query = ExerciseQuery {
        range: (range != Range::default()).then(|| progress::range_key(range).to_owned()),
        ..ExerciseQuery::keeping_back(cx)
    };
    href!(exercise_page, exercise_id: exercise.get())
        .query(query)
        .resolve(cx)
}
