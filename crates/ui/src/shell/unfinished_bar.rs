use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, class, component, view},
};

use super::UnfinishedSession;
use crate::examples::Example;

/// The bar above the [`tab_bar`](super::tab_bar::tab_bar) on every page but
/// the unfinished Session's own: its name and how it's going, and Resume. The
/// whole bar is the link.
#[component]
pub async fn unfinished_bar(cx: &Cx, session: UnfinishedSession) -> Result<impl View> {
    Ok(view! {
        <a
            href=(session.href)
            aria-label=(format!("Resume {}", session.name))
            class=(class!(
                "flex h-12 min-w-0 items-center gap-3 rounded-full bg-primary px-4",
                "text-sm text-primary-foreground shadow-float outline-none",
                "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2",
                "focus-visible:ring-offset-background active:bg-primary/90",
            ))
        >
            <span class="size-2 flex-none rounded-full bg-primary-foreground"></span>
            <span class="min-w-0 flex-1 truncate">
                <span class="font-semibold">(session.name)</span>
                " · "
                (session.progress)
            </span>
            <span class="flex-none font-semibold">"Resume"</span>
        </a>
    })
}

pub(super) const EXAMPLES: &[Example] = &[Example {
    component: "unfinished-bar",
    name: "in-progress",
    render: |cx| {
        view! {
            unfinished_bar(session: UnfinishedSession {
                href: "#session".to_owned(),
                name: "Ad hoc Session".to_owned(),
                progress: "0:42 · 3/5 sets".to_owned(),
            })
        }
        .boxed()
    },
}];
