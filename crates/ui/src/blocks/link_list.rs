use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{Child, View, ViewExt as _, attributes, class, component, view},
};

use crate::{examples::Example, icons};

/// A bordered list of [`link_row`]s.
#[component]
pub async fn link_list(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
    Ok(view! {
        <ul class="divide-y divide-border overflow-hidden rounded-xl border border-border bg-card text-card-foreground">
            (child)
        </ul>
    })
}

/// What following a [`link_row`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkRowKind {
    /// Opens the thing the row names, marked with an arrow.
    #[default]
    Open,
    /// Starts adding something to the list, marked with a plus.
    Add,
}

/// A full-width row of a [`link_list`] that links to `href`, tall enough to
/// tap. A long label wraps.
#[component]
pub async fn link_row(
    cx: &Cx,
    #[into] label: String,
    #[into] href: String,
    #[default] kind: LinkRowKind,
) -> Result<impl View> {
    Ok(view! {
        <li>
            <a
                href=(href)
                class=(class!(
                    "flex min-h-12 items-center gap-3 px-4 py-3 text-base transition-colors",
                    "outline-none hover:bg-foreground/5 active:bg-foreground/10",
                    "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
                    "font-medium" if kind == LinkRowKind::Add,
                ))
            >
                if kind == LinkRowKind::Add {
                    icon(data: icons::PLUS, attrs: attributes! { class="size-5 flex-none" })
                }
                <span class="min-w-0 flex-1 break-words">(label)</span>
                if kind == LinkRowKind::Open {
                    icon(
                        data: icons::CHEVRON_RIGHT,
                        attrs: attributes! { class="size-5 flex-none text-muted-foreground" },
                    )
                }
            </a>
        </li>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "link-list",
        name: "default",
        render: |cx| {
            view! {
                link_list(
                    link_row(label: "New Exercise", href: "#new", kind: LinkRowKind::Add)
                    link_row(label: "Bench Press", href: "#bench-press")
                    link_row(label: "Squat", href: "#squat")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "link-list",
        name: "long-labels",
        render: |cx| {
            view! {
                link_list(
                    link_row(
                        label: "Close-Grip Bench Press with a Two Second Pause on the Chest",
                        href: "#long",
                    )
                    link_row(
                        label: "Supercalifragilisticexpialidocioussquatwithoutanyspaces",
                        href: "#unbroken",
                    )
                )
            }
            .boxed()
        },
    },
];
