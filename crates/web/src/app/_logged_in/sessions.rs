use db::sessions::NewSession;
use domain::session::{self, Status, Summary};
use topcoat::{
    Result,
    context::Cx,
    router::{
        error::{SeeOther, see_other},
        page, route,
    },
    view::{View, view},
};
use ui::{
    blocks::{
        empty_state::empty_state,
        link_list::{link_list, link_row},
    },
    layout::{Gap, section::section, stack::stack},
    shell::Tab,
};

use crate::{
    auth::{clock, require_user},
    local_time::{self, local_now},
    pool,
    shell::shell,
};

pub(crate) mod session_id;

#[page]
pub(crate) async fn sessions_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let sessions = db::sessions::list(pool(cx), user).await?;
    let empty = sessions.is_empty();
    let groups = by_month(sessions);
    Ok(view! {
        shell(
            title: "Sessions",
            tab: Tab::Sessions,
            if empty {
                empty_state(
                    title: "No Sessions yet",
                    description: "Every Session you log shows up here, newest first.",
                )
            }
            stack(
                gap: Gap::Lg,
                for (title, summaries) in groups {
                    section(
                        title: title,
                        link_list(
                            for summary in summaries {
                                session_row(summary: summary)
                            }
                        )
                    )
                }
            )
        )
    })
}

#[topcoat::view::component]
async fn session_row(cx: &Cx, summary: Summary) -> Result<impl View> {
    let mut detail = vec![local_time::progress(&summary, local_now(cx))];
    if matches!(summary.session.status, Status::Finished { .. }) {
        detail.push(format!("{} sets", summary.filled_in));
    }
    Ok(view! {
        link_row(
            href: session_id::session_href(cx, summary.session.id),
            detail: detail,
            label: summary.session.name,
        )
    })
}

fn by_month(sessions: Vec<Summary>) -> Vec<(String, Vec<Summary>)> {
    let mut groups: Vec<(String, Vec<Summary>)> = Vec::new();
    for summary in sessions {
        let title = match summary.session.status {
            Status::Finished { started, .. } => session::month(started),
            Status::NotStarted | Status::InProgress { .. } => "Unfinished".to_owned(),
        };
        match groups.last_mut() {
            Some((last, group)) if *last == title => group.push(summary),
            _ => groups.push((title, vec![summary])),
        }
    }
    groups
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
