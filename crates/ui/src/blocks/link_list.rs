use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{Child, View, ViewExt as _, attributes, class, component, view},
};

use crate::{examples::Example, icons};

/// A bordered list of rows: [`link_row`]s,
/// [`choice_row`](super::choice_row::choice_row)s or
/// [`edit_row`](super::edit_row::edit_row)s.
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
/// tap. A long label wraps. On a second line go a small `tag` and the parts of
/// `detail`, joined with commas; it breaks between parts where it can, so each
/// one stays readable. `value`, at the end of the row, is the setting it opens.
#[component]
pub async fn link_row(
    cx: &Cx,
    #[into] label: String,
    #[into] href: String,
    #[default] kind: LinkRowKind,
    #[default] tag: Option<String>,
    #[default] detail: Vec<String>,
    #[default] value: Option<String>,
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
                row_text(label: label, tag: tag, detail: detail)
                if let Some(value) = value {
                    " "
                    <span class="min-w-0 max-w-3/5 break-words text-right text-muted-foreground">(value)</span>
                }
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

#[component]
pub(super) async fn row_text(
    cx: &Cx,
    label: String,
    tag: Option<String>,
    detail: Vec<String>,
) -> Result<impl View> {
    let last = detail.len().saturating_sub(1);
    let has_second_line = tag.is_some() || !detail.is_empty();
    Ok(view! {
        <span class="flex min-w-0 flex-1 flex-col gap-1">
            <span class="break-words">(label)</span>
            if has_second_line {
                " "
                <span class="text-sm leading-snug text-muted-foreground">
                    if let Some(tag) = tag {
                        <span class="mr-1 inline-block rounded-md bg-foreground/10 px-1.5 py-0.5 text-xs font-medium text-foreground">
                            (tag)
                        </span>
                        " "
                    }
                    for (index, part) in detail.into_iter().enumerate() {
                        <span class="inline-block">
                            (part)
                            if index < last {
                                ","
                            }
                        </span>
                        if index < last {
                            " "
                        }
                    }
                </span>
            }
        </span>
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
    Example {
        component: "link-list",
        name: "details",
        render: |cx| {
            view! {
                link_list(
                    link_row(
                        label: "Squat",
                        href: "#squat",
                        detail: vec!["1–3 @8".to_owned(), "3 × Backoff 4–6 @8 · 85%".to_owned()],
                    )
                    link_row(
                        label: "Lat Pulldown",
                        href: "#lat-pulldown",
                        detail: vec![
                            "2 × Myo-rep 12–15 @9 + 4 × 5".to_owned(),
                            "To Failure 10–15".to_owned(),
                            "Backoff any reps".to_owned(),
                        ],
                    )
                    link_row(
                        label: "Set 1",
                        href: "#set-1",
                        tag: Some("Backoff".to_owned()),
                        detail: vec!["4–6 @8 · 85%".to_owned()],
                    )
                    link_row(label: "Set 2", href: "#set-2", tag: Some("To Failure".to_owned()))
                )
            }
            .boxed()
        },
    },
    Example {
        component: "link-list",
        name: "values",
        render: |cx| {
            view! {
                link_list(
                    link_row(
                        label: "Name",
                        href: "#name",
                        value: Some("Powerlifting Focus Day 2".to_owned()),
                    )
                    link_row(label: "Next Workout", href: "#next", value: Some("None".to_owned()))
                )
            }
            .boxed()
        },
    },
];
