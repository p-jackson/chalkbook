//! `row`: children side by side.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, class, component, view},
};

use super::{Align, Gap, stack::stack};
use crate::examples::{Example, placeholder};

/// Where children sit along a [`row`], and where the spare space goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// The first child at the start, the last at the end, and the spare space
    /// shared between them.
    Between,
}

impl Justify {
    fn class(self) -> &'static str {
        match self {
            Self::Start => "justify-start",
            Self::Center => "justify-center",
            Self::End => "justify-end",
            Self::Between => "justify-between",
        }
    }
}

/// Lays its children out in a line, `gap` apart, centred vertically unless
/// `align` says otherwise.
#[component]
pub async fn row(
    cx: &Cx,
    #[default] gap: Gap,
    #[default(Align::Center)] align: Align,
    #[default] justify: Justify,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class=(class!("flex flex-row", gap.class(), align.class(), justify.class()))>
            (child)
        </div>
    })
}

pub(super) const EXAMPLES: &[Example] = &[
    Example {
        component: "row",
        name: "default",
        render: |cx| {
            view! {
                row(
                    placeholder(label: "First")
                    placeholder(label: "Second")
                    placeholder(label: "Third")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "row",
        name: "gaps",
        render: |cx| {
            view! {
                stack(
                    for gap in [Gap::None, Gap::Xs, Gap::Sm, Gap::Md, Gap::Lg, Gap::Xl] {
                        row(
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
        component: "row",
        name: "justify",
        render: |cx| {
            view! {
                stack(
                    for justify in [Justify::Start, Justify::Center, Justify::End, Justify::Between] {
                        row(
                            justify: justify,
                            placeholder(label: format!("{justify:?}"))
                            placeholder(label: "Next")
                        )
                    }
                )
            }
            .boxed()
        },
    },
    Example {
        component: "row",
        name: "align",
        render: |cx| {
            view! {
                stack(
                    for align in [Align::Start, Align::Center, Align::End, Align::Stretch] {
                        row(
                            align: align,
                            stack(
                                gap: Gap::Xs,
                                placeholder(label: format!("{align:?}"))
                                placeholder(label: "Tall")
                            )
                            placeholder(label: "Short")
                        )
                    }
                )
            }
            .boxed()
        },
    },
];
