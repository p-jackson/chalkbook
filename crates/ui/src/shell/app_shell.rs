//! `app_shell`: the frame of every logged-in page.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, component, view},
};

use super::{
    AccountLink, BackLink, Tab, TabLinks, back_button::back_button, example_links,
    page_header::page_header, tab_bar::tab_bar,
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
/// at its end to scroll out from under it.
#[component]
pub async fn app_shell(
    cx: &Cx,
    #[into] title: String,
    tab: Tab,
    links: TabLinks,
    #[default] account: Option<AccountLink>,
    #[default] back: Option<BackLink>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <main class="shell-inset mx-auto flex min-h-dvh w-full max-w-md flex-col gap-6">
            page_header(title: title, account: account)
            (child)
        </main>
        <div class="bar-inset fixed inset-x-0 bottom-0 z-10 mx-auto flex max-w-md items-center gap-2">
            if let Some(back) = back {
                back_button(back: back)
            }
            tab_bar(current: tab, links: links)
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
];
