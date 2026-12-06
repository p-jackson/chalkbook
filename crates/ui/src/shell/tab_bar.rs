//! `tab_bar`: the four tabs, with the current one marked.

use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{View, ViewExt as _, attributes, class, component, view},
};

use super::{Tab, TabLinks, example_links};
use crate::examples::Example;

/// A rounded bar of tab links, `current` marked as the page's. It fills the
/// width it's given; [`app_shell`](super::app_shell::app_shell) floats it at
/// the bottom of the screen.
#[component]
pub async fn tab_bar(cx: &Cx, current: Tab, links: TabLinks) -> Result<impl View> {
    Ok(view! {
        <nav
            aria-label="Tabs"
            class=(class!(
                "flex h-16 min-w-0 flex-1 items-stretch gap-1 rounded-full border border-border p-1",
                "bg-card/85 shadow-float backdrop-blur-md",
            ))
        >
            for tab in Tab::ALL {
                <a
                    href=(links.href(tab))
                    aria-current=((tab == current).then_some("page"))
                    class=(class!(
                        "flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 rounded-full",
                        "text-xs font-medium transition-colors outline-none",
                        "focus-visible:ring-2 focus-visible:ring-ring",
                        "bg-foreground/10 text-foreground" if tab == current,
                        "text-muted-foreground hover:text-foreground" if tab != current,
                    ))
                >
                    icon(data: tab.icon(), attrs: attributes! { class="size-6" })
                    <span>(tab.label())</span>
                </a>
            }
        </nav>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "tab-bar",
        name: "today",
        render: |cx| view! { tab_bar(current: Tab::Today, links: example_links()) }.boxed(),
    },
    Example {
        component: "tab-bar",
        name: "progress",
        render: |cx| view! { tab_bar(current: Tab::Progress, links: example_links()) }.boxed(),
    },
];
