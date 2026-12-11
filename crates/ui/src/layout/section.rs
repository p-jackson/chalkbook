use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{Child, View, ViewExt as _, attributes, class, component, view},
};

use super::{Gap, stack::stack};
use crate::{
    examples::{Example, placeholder},
    icons,
};

/// A link at the end of a [`section`]'s heading, such as Edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionAction {
    pub label: String,
    pub href: String,
}

/// A `<section>` with a small heading above its children, which stack `gap`
/// apart. With an `href`, the heading links there, marked with an arrow. An
/// `action` sits beside the heading.
#[component]
pub async fn section(
    cx: &Cx,
    #[into] title: String,
    #[default] href: Option<String>,
    #[default(Gap::Sm)] gap: Gap,
    #[default] action: Option<SectionAction>,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-4">
                <h2 class="text-sm font-medium text-muted-foreground">
                    if let Some(href) = href {
                        <a
                            href=(href)
                            class=(class!(
                                "-my-2.5 flex min-h-11 items-center gap-0.5 rounded-md outline-none",
                                "hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring",
                            ))
                        >
                            (title)
                            icon(data: icons::CHEVRON_RIGHT, attrs: attributes! { class="size-4 flex-none" })
                        </a>
                    } else {
                        (title)
                    }
                </h2>
                if let Some(action) = action {
                    <a
                        href=(action.href)
                        class=(class!(
                            "-my-2.5 flex min-h-11 min-w-11 items-center justify-end rounded-md",
                            "text-sm font-semibold text-foreground outline-none",
                            "focus-visible:ring-2 focus-visible:ring-ring",
                        ))
                    >
                        (action.label)
                    </a>
                }
            </div>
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
    Example {
        component: "section",
        name: "with-link",
        render: |cx| {
            view! {
                section(
                    title: "Squat",
                    href: Some("#squat".to_owned()),
                    action: Some(SectionAction {
                        label: "Swap".to_owned(),
                        href: "#swap".to_owned(),
                    }),
                    placeholder(label: "Set boxes")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "section",
        name: "with-action",
        render: |cx| {
            view! {
                section(
                    title: "Exercises",
                    action: Some(SectionAction {
                        label: "Edit".to_owned(),
                        href: "#edit".to_owned(),
                    }),
                    placeholder(label: "Squat")
                )
            }
            .boxed()
        },
    },
];
