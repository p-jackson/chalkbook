use super::super::{after_change_href, parent, requested_log, session_id, tab};
use crate::{
    auth::require_user,
    exercise_picker::{PickForm, Picked, exercise_picker, pick},
    pool,
    shell::shell,
};
use topcoat::{
    Result,
    context::Cx,
    router::{
        content::Form,
        error::{RouterErrorExt as _, SeeOther, see_other},
        href, page, route,
    },
    view::{View, view},
};

#[page]
pub(crate) async fn add_exercise_page(cx: &Cx) -> Result<impl View> {
    let log = requested_log(cx).await?;
    let id = log.session.id.get();
    Ok(view! {
        shell(
            title: "Add exercise",
            tab: tab(&log),
            parent: Some(parent(cx, &log)),
            exercise_picker(
                search: href!(add_exercise_page, session_id: id).resolve(cx),
                pick: href!(add_exercise, session_id: id).resolve(cx),
            )
        )
    })
}

#[route(POST)]
async fn add_exercise(cx: &Cx, Form(form): Form<PickForm>) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let log = requested_log(cx).await?;
    let session = log.session.id;
    let mut tx = db::write_tx(pool(cx)).await?;
    let exercise = match pick(&mut tx, user, form).await? {
        Picked::Exercise(exercise) => exercise,
        Picked::SearchAgain(query) => {
            let picker = href!(add_exercise_page, session_id: session.get()).query(query);
            return Ok(see_other(picker.resolve(cx)));
        }
    };
    let added = db::session_exercises::add(&mut tx, user, session, exercise).await?;
    added.ok_or_not_found()?;
    tx.commit().await?;
    Ok(see_other(after_change_href(cx, &log)))
}
