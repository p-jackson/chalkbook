//! `/account`: who's logged in, and logging out. Reached from the avatar on
//! each tab root, and under the Today tab.

use topcoat::{
    Result,
    context::Cx,
    router::{href, page},
    view::{View, attributes, view},
};
use ui::{
    components::button::{ButtonVariant, button},
    layout::{section::section, stack::stack},
    shell::Tab,
};

use crate::{
    app::{_logged_in::home, logout},
    auth::require_user,
    pool,
    shell::{Parent, shell},
};

#[page]
pub(crate) async fn account_page(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    let email = db::users::email(pool(cx), user).await?.unwrap_or_default();
    let parent = Parent {
        href: href!(home).resolve(cx),
        title: "Today",
    };
    Ok(view! {
        shell(
            title: "Account",
            tab: Tab::Today,
            parent: Some(parent),
            section(title: "Email", <p>(email)</p>)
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
    })
}
