use db::sessions::NewSession;
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, see_other},
        page, route,
    },
    view::{View, view},
};
use ui::{blocks::empty_state::empty_state, shell::Tab};

use crate::{
    auth::{clock, require_user},
    pool,
    shell::shell,
};

pub(crate) mod session_id;

#[page]
pub(crate) async fn sessions_page(cx: &Cx) -> Result<impl View> {
    Ok(view! {
        shell(
            title: "Sessions",
            tab: Tab::Sessions,
            empty_state(
                title: "No Sessions yet",
                description: "Every Session you log shows up here, newest first.",
            )
        )
    })
}

#[route(POST)]
pub(crate) async fn start_empty_session(cx: &Cx) -> Result<SeeOther> {
    let user = require_user(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    let id = match db::sessions::create(&mut tx, user, clock(cx).now()).await? {
        NewSession::Created(id) | NewSession::AlreadyUnfinished(id) => id,
    };
    tx.commit().await?;
    Ok(see_other(session_id::session_href(cx, id)))
}
