use topcoat::{
    Result,
    context::Cx,
    router::{href, query_params},
    view::{Child, View, component, view},
};
use ui::shell::{AccountLink, BackLink, Tab, TabLinks, app_shell::app_shell};

use crate::{
    app::_logged_in::{account, home, progress, sessions, workouts},
    auth::{self, require_user},
    pool,
};

pub(crate) struct Parent {
    pub(crate) href: String,
    pub(crate) title: &'static str,
}

#[query_params]
struct BackQuery {
    back: Option<String>,
}

#[component]
pub(crate) async fn shell(
    cx: &Cx,
    #[into] title: String,
    tab: Tab,
    #[default] parent: Option<Parent>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let user = require_user(cx).await?;
    let (account, back) = match parent {
        None => {
            let email = db::users::email(pool(cx), user).await?.unwrap_or_default();
            let account = AccountLink {
                href: href!(account::account_page).resolve(cx),
                email,
            };
            (Some(account), None)
        }
        Some(parent) => (None, Some(back_link(cx, parent))),
    };
    let links = TabLinks {
        today: href!(home).resolve(cx),
        sessions: href!(sessions::sessions_page).resolve(cx),
        workouts: href!(workouts::workouts_page).resolve(cx),
        progress: href!(progress::progress_page).resolve(cx),
    };
    Ok(view! {
        app_shell(title: title, tab: tab, links: links, account: account, back: back, (child))
    })
}

pub(crate) fn back_override(cx: &Cx) -> Option<&str> {
    query_params::<BackQuery>(cx)
        .ok()
        .and_then(|query| query.back.as_deref())
        .and_then(auth::local_path)
}

fn back_link(cx: &Cx, parent: Parent) -> BackLink {
    match back_override(cx) {
        Some(back) => BackLink {
            href: back.to_owned(),
            label: "Back".to_owned(),
        },
        None => BackLink {
            href: parent.href,
            label: format!("Back to {}", parent.title),
        },
    }
}
