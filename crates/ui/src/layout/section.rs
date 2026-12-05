//! `section`: a titled group of content within a screen.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, class, component, view},
};

use super::{Gap, stack::stack};
use crate::examples::{Example, placeholder};

/// A `<section>` with a small heading above its children, which stack `gap`
/// apart.
#[component]
pub async fn section(
    cx: &Cx,
    #[into] title: String,
    #[default(Gap::Sm)] gap: Gap,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <section class="flex flex-col gap-2">
            <h2 class="text-sm font-medium text-muted-foreground">(title)</h2>
            <div class=(class!("flex flex-col", gap.class()))>
                (child)
            </div>
        </section>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "section",
        name: "default",
        render: |cx| {
            view! {
                section(
                    title: "Exercises",
                    placeholder(label: "Squat")
                    placeholder(label: "Bench Press")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "section",
        name: "gaps",
        render: |cx| {
            view! {
                stack(
                    gap: Gap::Xl,
                    for gap in [Gap::None, Gap::Sm, Gap::Lg] {
                        section(
                            title: format!("{gap:?}"),
                            gap: gap,
                            placeholder(label: "First")
                            placeholder(label: "Second")
                        )
                    }
                )
            }
            .boxed()
        },
    },
];
