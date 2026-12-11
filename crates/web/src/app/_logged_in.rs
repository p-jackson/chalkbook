use topcoat::{
    Result,
    context::Cx,
    router::{Slot, error::see_other, href, layout, page},
    view::{View, attributes, view},
};
use ui::{
    blocks::link_list::{link_list, link_row},
    components::button::{ButtonSize, button},
    layout::{section::section, stack::stack},
    shell::Tab,
    text::note,
};

use crate::{
    auth::require_user,
    local_time::{self, local_now},
    pool,
    shell::shell,
};

pub(crate) mod account;
pub(crate) mod exercises;
pub(crate) mod progress;
pub(crate) mod sessions;
pub(crate) mod workouts;

#[layout]
async fn logged_in_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    require_user(cx).await?;
    Ok(view! { (slot) })
}

#[page]
pub(crate) async fn home(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    if let Some(unfinished) = db::sessions::unfinished(pool(cx), user).await? {
        let href = sessions::session_id::session_href(cx, unfinished.session.id);
        return Err(see_other(href).into());
    }
    let last = db::sessions::last_finished(pool(cx), user).await?;
    let now = local_now(cx);
    Ok(view! {
        shell(
            title: "Today",
            tab: Tab::Today,
            <form method="post" action=(href!(sessions::start_empty_session).resolve(cx))>
                stack(
                    button(size: ButtonSize::Lg, attrs: attributes! { type="submit" }, "Start an empty Session")
                    note("Add exercises as you go. You can press Start when you get to the gym.")
                )
            </form>
            if let Some(last) = last {
                section(
                    title: "Last Session",
                    link_list(
                        link_row(
                            href: sessions::session_id::session_href(cx, last.session.id),
                            detail: vec![
                                local_time::progress(&last, now),
                                format!("{} sets", last.filled_in),
                            ],
                            label: last.session.name,
                        )
                    )
                )
            }
        )
    })
}
