use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{Attributes, View, ViewExt as _, attributes, class, component, view},
};

use super::link_list::link_list;
use crate::{examples::Example, icons};

/// What pressing a [`choice_row`] does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChoiceKind {
    /// Picks what the row names. The current pick has a tick.
    #[default]
    Pick,
    /// Adds what the row names, marked with a plus, and picks it.
    Add,
}

/// A row of a [`link_list`] that submits the form around the list. `attrs` go
/// on its button: the `name` and `value` that say what was picked.
#[component]
pub async fn choice_row(
    cx: &Cx,
    #[into] label: String,
    #[default] kind: ChoiceKind,
    #[default] selected: bool,
    #[default] attrs: Attributes,
) -> Result<impl View> {
    Ok(view! {
        <li>
            <button
                type="submit"
                aria-current=(selected.then_some("true"))
                class=(class!(
                    "flex min-h-12 w-full items-center gap-3 px-4 py-3 text-left text-base transition-colors",
                    "outline-none hover:bg-foreground/5 active:bg-foreground/10",
                    "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset",
                    "font-medium" if kind == ChoiceKind::Add || selected,
                ))
                (attrs)
            >
                if kind == ChoiceKind::Add {
                    icon(data: icons::PLUS, attrs: attributes! { class="size-5 flex-none" })
                }
                <span class="min-w-0 flex-1 break-words">(label)</span>
                if selected {
                    icon(data: icons::CHECK, attrs: attributes! { class="size-5 flex-none" })
                }
            </button>
        </li>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "choice-row",
    name: "default",
    render: |cx| {
        view! {
            link_list(
                choice_row(label: "None")
                choice_row(label: "Powerlifting Focus Day 2", selected: true)
                choice_row(label: "Create “Zercher Squat”", kind: ChoiceKind::Add)
            )
        }
        .boxed()
    },
}];
