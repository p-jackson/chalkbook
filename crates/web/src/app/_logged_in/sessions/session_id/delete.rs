use domain::session::{self, Status};
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, not_found, see_other},
        href, page, route,
    },
    view::{View, attributes, view},
};
use ui::{
    components::button::{ButtonVariant, button},
    layout::stack::stack,
};

use super::{super::sessions_page, parent, requested_log, session_id, tab};
use crate::{auth::require_user, pool, shell::shell};

#[page]
pub(crate) async fn delete_session_page(cx: &Cx) -> Result<impl View> {
    let log = requested_log(cx).await?;
    let filled_in = log
        .exercises
        .iter()
        .flat_map(|exercise| &exercise.sets)
        .filter(|set| session::is_filled_in(&set.done))
        .count();
    let when = match log.session.status {
        Status::InProgress { started } | Status::Finished { started, .. } => {
            format!(" from {}", session::day(started))
        }
        Status::NotStarted => String::new(),
    };
    let sets = if filled_in == 1 { "set" } else { "sets" };
    Ok(view! {
        shell(
            title: "Delete Session?",
            tab: tab(&log),
            parent: Some(parent(cx, &log)),
            <p>
                (format!(
                    "\u{201c}{}\u{201d}{when} and its {filled_in} {sets} will be gone from your history.",
                    log.session.name,
                ))
            </p>
            <form method="post" action=(href!(delete_session, session_id: log.session.id.get()).resolve(cx))>
                stack(
                    button(
                        variant: ButtonVariant::Destructive,
                        attrs: attributes! { type="submit" },
                        "Delete Session"
                    )
                )
            </form>
        )
    })
}

#[route(POST)]
async fn delete_session(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let log = requested_log(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let deleted =
        db::sessions::delete(&mut tx, user, log.session.id, crate::auth::clock(cx).now()).await?;
    tx.commit().await?;
    if !deleted {
        return Err(not_found().into());
    }
    Ok(see_other(href!(sessions_page).resolve(cx)))
}
