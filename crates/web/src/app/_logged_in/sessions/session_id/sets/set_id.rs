use domain::{
    model::{LocalDateTime, SetId},
    session::{self, Log},
};
use serde::Deserialize;
use topcoat::{
    Result,
    context::Cx,
    router::{
        StatusCode,
        content::Form,
        error::{RouterErrorExt as _, not_found, see_other},
        href, module_param, page,
    },
    view::{View, attributes, component, view},
};
use ui::{
    blocks::text_field::text_field,
    components::button::{ButtonSize, button},
    layout::stack::stack,
};

use super::{
    super::{editing_href, parent, requested_finished_log, session_id, tab},
    set_title,
};
use crate::{auth::require_user, pool, shell::shell};

module_param!(pub(crate) set_id: i64 else not_found);

const ENTER_A_TIME: &str = "Enter a date and time";

#[derive(Deserialize)]
struct LoggedForm {
    logged: String,
}

#[page]
pub(crate) async fn set_page(cx: &Cx) -> Result<impl View> {
    let (log, title, logged) = requested_set(cx).await?;
    let value = session::datetime_input(logged);
    Ok(view! { set_screen(log: log, title: title, value: value, error: None) })
}

#[page(POST)]
async fn backdate_set(cx: &Cx, Form(form): Form<LoggedForm>) -> Result<impl View> {
    let user = require_user(cx).await?;
    let (log, title, _) = requested_set(cx).await?;
    if let Some(at) = session::parse_datetime_input(&form.logged) {
        let set = SetId::new(*set_id(cx)?);
        let mut tx = db::write_tx(pool(cx)).await?;
        let changed = db::sets::set_logged(&mut tx, user, set, at).await?;
        tx.commit().await?;
        if !changed {
            return Err(not_found().into());
        }
        return Err(see_other(editing_href(cx, log.session.id)).into());
    }
    Ok(view! {
        (StatusCode::UNPROCESSABLE_ENTITY)
        set_screen(log: log, title: title, value: form.logged, error: Some(ENTER_A_TIME.to_owned()))
    })
}

#[component]
async fn set_screen(
    cx: &Cx,
    log: Log,
    title: String,
    value: String,
    error: Option<String>,
) -> Result<impl View> {
    let action = href!(
        backdate_set,
        session_id: log.session.id.get(),
        set_id: *set_id(cx)?
    )
    .resolve(cx);
    Ok(view! {
        shell(
            title: title,
            tab: tab(&log),
            parent: Some(parent(cx, &log)),
            <form method="post" action=(action)>
                stack(
                    text_field(
                        label: "Done at",
                        description: Some("Change it to backdate this set.".to_owned()),
                        error: error,
                        attrs: attributes! { name="logged" type="datetime-local" value=(value) },
                    )
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Save")
                )
            </form>
        )
    })
}

async fn requested_set(cx: &Cx) -> Result<(Log, String, LocalDateTime)> {
    let log = requested_finished_log(cx).await?;
    let id = SetId::new(*set_id(cx)?);
    let found = log.exercises.iter().find_map(|exercise| {
        let (index, set) = exercise
            .sets
            .iter()
            .enumerate()
            .find(|(_, set)| set.id == id)?;
        Some((set_title(exercise, index), set.logged?))
    });
    let (title, logged) = found.ok_or_not_found()?;
    Ok((log, title, logged))
}
