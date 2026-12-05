//! `screen`: the frame of a whole page.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, component, view},
};

use super::{Gap, section::section};
use crate::examples::{Example, placeholder};

/// A page's `<main>`: a phone-width column with the page title as its `<h1>`,
/// padded clear of the notch and home indicator, with its children stacked
/// below the title.
#[component]
pub async fn screen(
    cx: &Cx,
    #[into] title: String,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <main class="screen-inset mx-auto flex min-h-dvh w-full max-w-md flex-col gap-6">
            <h1 class="text-2xl font-semibold tracking-tight">(title)</h1>
            (child)
        </main>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "screen",
        name: "title-only",
        render: |cx| view! { screen(title: "Chalkbook") }.boxed(),
    },
    Example {
        component: "screen",
        name: "with-sections",
        render: |cx| {
            view! {
                screen(
                    title: "Powerlifting Focus Day 2",
                    section(
                        title: "Today",
                        placeholder(label: "Squat")
                        placeholder(label: "Paused Bench Press")
                    )
                    section(
                        title: "Next",
                        gap: Gap::Xs,
                        placeholder(label: "Romanian Deadlift")
                    )
                )
            }
            .boxed()
        },
    },
];
