//! `stack`: children one above the other.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, class, component, view},
};

use super::{Align, Gap};
use crate::examples::{Example, placeholder};

/// Lays its children out in a column, `gap` apart. They fill the width unless
/// `align` says otherwise.
#[component]
pub async fn stack(
    cx: &Cx,
    #[default] gap: Gap,
    #[default(Align::Stretch)] align: Align,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class=(class!("flex flex-col", gap.class(), align.class()))>
            (child)
        </div>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "stack",
        name: "default",
        render: |cx| {
            view! {
                stack(
                    placeholder(label: "First")
                    placeholder(label: "Second")
                    placeholder(label: "Third")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "stack",
        name: "gaps",
        render: |cx| {
            view! {
                stack(
                    gap: Gap::Xl,
                    for gap in [Gap::None, Gap::Xs, Gap::Sm, Gap::Md, Gap::Lg, Gap::Xl] {
                        stack(
                            gap: gap,
                            placeholder(label: format!("{gap:?}"))
                            placeholder(label: format!("{gap:?}"))
                        )
                    }
                )
            }
            .boxed()
        },
    },
    Example {
        component: "stack",
        name: "align",
        render: |cx| {
            view! {
                stack(
                    gap: Gap::Lg,
                    for align in [Align::Start, Align::Center, Align::End, Align::Stretch] {
                        stack(
                            align: align,
                            placeholder(label: format!("{align:?}"))
                        )
                    }
                )
            }
            .boxed()
        },
    },
];
