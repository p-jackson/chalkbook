//! The frame every logged-in page renders inside: [`shell`] fills in `ui`'s
//! `app_shell` with the app's routes (Prototype: app shell and navigation, #21).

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

/// A drill-down page's hierarchical parent: where its back button goes unless
/// the request's `?back=` says otherwise.
pub(crate) struct Parent {
    pub(crate) href: String,
    /// The parent page's title, as in "Back to Today".
    pub(crate) title: &'static str,
}

/// `?back=<local path>`: where a page reached from several places came from.
#[query_params]
struct BackQuery {
    back: Option<String>,
}

/// A logged-in page titled `title`, under `tab`. A tab root has no `parent`
/// and shows the Account avatar; a drill-down page has a `parent` and a back
/// button instead.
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

/// The request's `?back=` if it's a path on this site, or else `parent`.
fn back_link(cx: &Cx, parent: Parent) -> BackLink {
    let back = query_params::<BackQuery>(cx)
        .ok()
        .and_then(|query| query.back.as_deref())
        .and_then(auth::local_path);
    match back {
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
