use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, class, component, view},
};

use crate::examples::Example;

/// One choice of a [`range_links`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeLink {
    pub label: String,
    pub href: String,
    /// Whether it's the range shown now.
    pub current: bool,
}

/// A row of equal-width links that switch what a page shows, such as how far
/// back its charts go, with the current one marked. Named `label` for screen
/// readers.
#[component]
pub async fn range_links(
    cx: &Cx,
    #[into] label: String,
    links: Vec<RangeLink>,
) -> Result<impl View> {
    Ok(view! {
        <nav aria-label=(label)>
            <ul class="grid auto-cols-fr grid-flow-col gap-1 rounded-lg bg-foreground/5 p-1">
                for link in links {
                    <li class="flex">
                        <a
                            href=(link.href)
                            aria-current=(link.current.then_some("page"))
                            class=(class!(
                                "flex h-9 flex-1 items-center justify-center rounded-md text-sm font-medium",
                                "whitespace-nowrap transition-colors outline-none",
                                "focus-visible:ring-2 focus-visible:ring-ring",
                                "bg-card text-card-foreground" if link.current,
                                "text-muted-foreground hover:text-foreground" if !link.current,
                            ))
                        >
                            (link.label)
                        </a>
                    </li>
                }
            </ul>
        </nav>
    })
}

fn links(current: usize) -> Vec<RangeLink> {
    ["12 wk", "6 mo", "1 yr", "All"]
        .into_iter()
        .enumerate()
        .map(|(index, label)| RangeLink {
            label: label.to_owned(),
            href: format!("#{index}"),
            current: index == current,
        })
        .collect()
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "range-links",
        name: "first",
        render: |cx| view! { range_links(label: "Range", links: links(0)) }.boxed(),
    },
    Example {
        component: "range-links",
        name: "last",
        render: |cx| view! { range_links(label: "Range", links: links(3)) }.boxed(),
    },
];
