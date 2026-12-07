use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{StaticClass, View, ViewExt as _, attributes, class, component, view},
};

use super::link_list::{link_list, row_text};
use crate::{examples::Example, icons};

const MOVE: StaticClass = class!(
    "flex size-11 touch-manipulation items-center justify-center rounded-lg text-foreground",
    "transition-colors outline-none hover:bg-foreground/5 active:bg-foreground/10",
    "focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-25",
);

/// Where an [`edit_row`] is in its list, so it isn't moved off either end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub first: bool,
    pub last: bool,
}

impl Place {
    /// The place of row `index` of `count`.
    pub const fn of(index: usize, count: usize) -> Self {
        Self {
            first: index == 0,
            last: index + 1 >= count,
        }
    }
}

/// A row of a [`link_list`] in Edit mode, with the same text as its
/// [`link_row`](super::link_list::link_row). Remove posts to `remove`, and the
/// arrows post `direction` (`up` or `down`) to `shift`. `id` is the row's
/// fragment, so the page can come back to it after a move with the arrows at
/// the same height on the screen.
#[component]
pub async fn edit_row(
    cx: &Cx,
    #[into] id: String,
    #[into] label: String,
    place: Place,
    remove: String,
    shift: String,
    #[default] tag: Option<String>,
    #[default] detail: Vec<String>,
) -> Result<impl View> {
    let remove_label = format!("Remove {label}");
    let up_label = format!("Move {label} up");
    let down_label = format!("Move {label} down");
    Ok(view! {
        <li id=(id) class="flex scroll-mt-32 items-center gap-1 py-2 pr-2 pl-1">
            <form method="post" action=(remove) class="flex-none">
                <button
                    type="submit"
                    aria-label=(remove_label)
                    class="group flex size-11 items-center justify-center rounded-lg outline-none focus-visible:ring-2 focus-visible:ring-ring"
                >
                    <span class="flex size-6 items-center justify-center rounded-full bg-destructive text-destructive-foreground group-active:bg-destructive/80">
                        icon(data: icons::MINUS, attrs: attributes! { class="size-4" })
                    </span>
                </button>
            </form>
            row_text(label: label, tag: tag, detail: detail)
            <form method="post" action=(shift) class="flex flex-none">
                <button
                    type="submit"
                    name="direction"
                    value="up"
                    aria-label=(up_label)
                    disabled=(place.first)
                    class=(MOVE)
                >
                    icon(data: icons::CHEVRON_UP, attrs: attributes! { class="size-5" })
                </button>
                <button
                    type="submit"
                    name="direction"
                    value="down"
                    aria-label=(down_label)
                    disabled=(place.last)
                    class=(MOVE)
                >
                    icon(data: icons::CHEVRON_DOWN, attrs: attributes! { class="size-5" })
                </button>
            </form>
        </li>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "edit-row",
    name: "default",
    render: |cx| {
        view! {
            link_list(
                edit_row(
                    id: "squat",
                    label: "Squat",
                    place: Place::of(0, 3),
                    remove: "#remove".to_owned(),
                    shift: "#shift".to_owned(),
                    detail: vec!["1–3 @8".to_owned(), "3 × Backoff 4–6 @8 · 85%".to_owned()],
                )
                edit_row(
                    id: "bench-press",
                    label: "Close-Grip Bench Press with a Pause",
                    place: Place::of(1, 3),
                    remove: "#remove".to_owned(),
                    shift: "#shift".to_owned(),
                )
                edit_row(
                    id: "set-3",
                    label: "Set 3",
                    place: Place::of(2, 3),
                    remove: "#remove".to_owned(),
                    shift: "#shift".to_owned(),
                    tag: Some("To Failure".to_owned()),
                    detail: vec!["10–15".to_owned()],
                )
            )
        }
        .boxed()
    },
}];
