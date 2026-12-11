use domain::{
    model::{SessionExerciseId, SessionId},
    session::{Log, SessionExercise},
};
use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{RouterErrorExt as _, SeeOther, not_found, see_other},
        href, module_param, route,
    },
};

use super::super::{editing_href, editing_row_href, requested_log, session_id};
use crate::{app::_logged_in::workouts::workout_id::ShiftForm, auth::require_user, pool};

pub(crate) mod swap;

module_param!(pub(crate) session_exercise_id: i64 else not_found);

#[route(POST "./remove")]
async fn remove_exercise(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (log, exercise) = requested_session_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let removed = db::session_exercises::remove(&mut tx, user, exercise.id).await?;
    tx.commit().await?;
    if !removed {
        return Err(not_found().into());
    }
    Ok(see_other(editing_href(cx, log.session.id)))
}

#[route(POST "./shift")]
async fn shift_exercise(cx: &Cx, Form(form): Form<ShiftForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (log, exercise) = requested_session_exercise(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let shifted =
        db::session_exercises::shift(&mut tx, user, exercise.id, form.direction.into()).await?;
    tx.commit().await?;
    if !shifted {
        return Err(not_found().into());
    }
    Ok(see_other(editing_row_href(
        cx,
        log.session.id,
        row_id(exercise.id),
    )))
}

pub(crate) async fn requested_session_exercise(cx: &Cx) -> Result<(Log, SessionExercise)> {
    let log = requested_log(cx).await?;
    let id = SessionExerciseId::new(*session_exercise_id(cx)?);
    let exercise = log
        .exercises
        .iter()
        .find(|exercise| exercise.id == id)
        .cloned()
        .ok_or_not_found()?;
    Ok((log, exercise))
}

pub(crate) fn remove_href(cx: &Cx, session: SessionId, exercise: SessionExerciseId) -> String {
    href!(remove_exercise, session_id: session.get(), session_exercise_id: exercise.get())
        .resolve(cx)
}

pub(crate) fn shift_href(cx: &Cx, session: SessionId, exercise: SessionExerciseId) -> String {
    href!(shift_exercise, session_id: session.get(), session_exercise_id: exercise.get())
        .resolve(cx)
}

pub(crate) fn row_id(exercise: SessionExerciseId) -> String {
    format!("exercise-{}", exercise.get())
}
