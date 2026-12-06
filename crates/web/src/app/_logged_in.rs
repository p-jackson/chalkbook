//! Everything behind a Login. The layout is the page guard: a logged-out
//! request for any page in this group is sent to log in (Auth and sign-up, #14).

use topcoat::{
    Result,
    context::Cx,
    router::{Slot, href, layout, page},
    view::{View, attributes, view},
};
use ui::{
    components::button::{ButtonVariant, button},
    layout::{screen::screen, stack::stack},
    text::note,
};

use crate::{app::logout, auth::require_user, pool};

#[layout]
async fn logged_in_layout(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    require_user(cx).await?;
    Ok(view! { (slot) })
}

/// `/`: a placeholder until the app shell (#29) gives it tabs.
#[page]
pub(crate) async fn home(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let email = db::users::email(pool(cx), user).await?.unwrap_or_default();
    Ok(view! {
        screen(
            title: "Chalkbook",
            stack(
                note("Logged in as " (email))
                <form method="post" action=(href!(logout::log_out))>
                    stack(
                        button(
                            variant: ButtonVariant::Outline,
                            attrs: attributes! { type="submit" },
                            "Log out"
                        )
                    )
                </form>
            )
        )
    })
}
