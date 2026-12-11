use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, component, view},
};

use super::{
    AccountLink, BackLink, Tab, TabLinks, UnfinishedSession, back_button::back_button,
    example_links, page_header::page_header, tab_bar::tab_bar, unfinished_bar::unfinished_bar,
};
use crate::{
    blocks::empty_state::empty_state,
    examples::{Example, placeholder},
    layout::section::section,
};

/// A logged-in page: a phone-width `<main>` with the [`page_header`] and the
/// page's children below it, and the [`tab_bar`] floating at the bottom of the
/// screen, `back` beside it on drill-down pages. The document scrolls; the bar
/// is `position: fixed`, clear of the home indicator, and the page leaves room
/// at its end to scroll out from under it. An `unfinished` Session shows as a
/// bar above the tab bar, and a dot on Today.
#[component]
pub async fn app_shell(
    cx: &Cx,
    #[into] title: String,
    tab: Tab,
    links: TabLinks,
    #[default] account: Option<AccountLink>,
    #[default] back: Option<BackLink>,
    #[default] unfinished: Option<UnfinishedSession>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    let has_unfinished = unfinished.is_some();
    Ok(view! {
        <main class="shell-inset mx-auto flex min-h-dvh w-full max-w-md flex-col gap-6">
            page_header(title: title, account: account)
            (child)
            if has_unfinished {
                <div aria-hidden="true" class="h-12 flex-none"></div>
            }
        </main>
        <div class="bar-inset fixed inset-x-0 bottom-0 z-10 mx-auto flex max-w-md flex-col gap-2">
            if let Some(session) = unfinished {
                unfinished_bar(session: session)
            }
            <div class="flex items-center gap-2">
                if let Some(back) = back {
                    back_button(back: back)
                }
                tab_bar(current: tab, links: links, unfinished: has_unfinished)
            </div>
        </div>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "app-shell",
        name: "tab-root",
        render: |cx| {
            view! {
                app_shell(
                    title: "Workouts",
                    tab: Tab::Workouts,
                    links: example_links(),
                    account: Some(AccountLink {
                        href: "#account".to_owned(),
                        email: "jo@example.test".to_owned(),
                    }),
                    empty_state(
                        title: "No Workouts yet",
                        description: "Workouts are the plans you follow in the gym.",
                    )
                )
            }
            .boxed()
        },
    },
    Example {
        component: "app-shell",
        name: "drill-down",
        render: |cx| {
            view! {
                app_shell(
                    title: "Powerlifting Focus Day 2",
                    tab: Tab::Workouts,
                    links: example_links(),
                    back: Some(BackLink {
                        href: "#workouts".to_owned(),
                        label: "Back to Workouts".to_owned(),
                    }),
                    section(
                        title: "Exercises",
                        placeholder(label: "Squat")
                        placeholder(label: "Paused Bench Press")
                        placeholder(label: "Romanian Deadlift")
                    )
                )
            }
            .boxed()
        },
    },
    Example {
        component: "app-shell",
        name: "unfinished-session",
        render: |cx| {
            view! {
                app_shell(
                    title: "Workouts",
                    tab: Tab::Workouts,
                    links: example_links(),
                    unfinished: Some(UnfinishedSession {
                        href: "#session".to_owned(),
                        name: "Ad hoc Session".to_owned(),
                        progress: "0:42 · 3/5 sets".to_owned(),
                    }),
                    empty_state(
                        title: "No Workouts yet",
                        description: "Workouts are the plans you follow in the gym.",
                    )
                )
            }
            .boxed()
        },
    },
];
