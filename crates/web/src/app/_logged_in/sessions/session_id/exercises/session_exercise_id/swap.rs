use domain::model::{SessionExerciseId, SessionId};
use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{SeeOther, not_found, see_other},
        href, page, route,
    },
    view::{View, view},
};
use ui::{shell::Tab, text::note};

use super::{
    super::super::{parent, session_href, session_id},
    requested_session_exercise, session_exercise_id,
};
use crate::{
    auth::require_user,
    exercise_picker::{PickForm, Picked, exercise_picker, pick},
    pool,
    shell::shell,
};

#[page]
async fn swap_page(cx: &Cx) -> Result<impl View> {
    let (log, exercise) = requested_session_exercise(cx).await?;
    let (session, replacing) = (log.session.id, exercise.id);
    Ok(view! {
        shell(
            title: "Swap exercise",
            tab: Tab::Today,
            parent: Some(parent(cx, &log)),
            note(
                (format!(
                    "{}\u{2019}s sets stay, and become the new Exercise\u{2019}s.",
                    exercise.name,
                ))
            )
            exercise_picker(
                search: swap_href(cx, session, replacing),
                pick: href!(swap_exercise, session_id: session.get(), session_exercise_id: replacing.get())
                    .resolve(cx),
            )
        )
    })
}

#[route(POST)]
async fn swap_exercise(cx: &Cx, Form(form): Form<PickForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let (log, exercise) = requested_session_exercise(cx).await?;
    let session = log.session.id;
    let mut tx = db::write_tx(pool(cx)).await?;
    let picked = match pick(&mut tx, user, form).await? {
        Picked::Exercise(picked) => picked,
        Picked::SearchAgain(query) => {
            let picker = href!(
                swap_page,
                session_id: session.get(),
                session_exercise_id: exercise.id.get()
            );
            return Ok(see_other(picker.query(query).resolve(cx)));
        }
    };
    let swapped = db::session_exercises::swap(&mut tx, user, exercise.id, picked).await?;
    tx.commit().await?;
    if !swapped {
        return Err(not_found().into());
    }
    Ok(see_other(session_href(cx, session)))
}

pub(crate) fn swap_href(cx: &Cx, session: SessionId, exercise: SessionExerciseId) -> String {
    href!(swap_page, session_id: session.get(), session_exercise_id: exercise.get()).resolve(cx)
}
