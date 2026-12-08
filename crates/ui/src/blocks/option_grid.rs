use topcoat::{
    Result,
    context::Cx,
    view::{Attributes, Child, View, ViewExt as _, attributes, class, component, view},
};

use crate::{examples::Example, layout::stack::stack};

/// How many [`option_button`]s go on each line of an [`option_grid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionColumns {
    Four,
    Five,
}

/// A group of [`option_button`]s of equal width, named `label` for screen
/// readers.
#[component]
pub async fn option_grid(
    cx: &Cx,
    #[into] label: String,
    columns: OptionColumns,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div
            role="group"
            aria-label=(label)
            class=(class!(
                "grid gap-1.5",
                "grid-cols-4" if columns == OptionColumns::Four,
                "grid-cols-5" if columns == OptionColumns::Five,
            ))
        >
            (child)
        </div>
    })
}

/// One of an [`option_grid`]'s choices. It submits the form around the grid:
/// `attrs` carry the `name` and `value` that say which was pressed.
#[component]
pub async fn option_button(
    cx: &Cx,
    selected: bool,
    #[default] attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <button
            type="submit"
            aria-pressed=(if selected { "true" } else { "false" })
            class=(class!(
                "flex h-11 min-w-0 touch-manipulation items-center justify-center rounded-lg border",
                "text-sm font-medium whitespace-nowrap transition-colors outline-none",
                "focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2",
                "focus-visible:ring-offset-background",
                "border-transparent bg-primary text-primary-foreground" if selected,
                "border-border bg-card text-card-foreground active:bg-foreground/10" if !selected,
            ))
            (attrs)
        >
            (child)
        </button>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "option-grid",
    name: "default",
    render: |cx| {
        view! {
            stack(
                option_grid(
                    label: "Set Type",
                    columns: OptionColumns::Four,
                    for name in ["Straight", "Backoff", "Myo-rep", "To Failure"] {
                        option_button(
                            selected: name == "Backoff",
                            attrs: attributes! { name="set_type" value=(name) },
                            (name)
                        )
                    }
                )
                option_grid(
                    label: "RPE",
                    columns: OptionColumns::Five,
                    for rpe in ["6", "6.5", "7", "7.5", "8", "8.5", "9", "9.5", "10", "None"] {
                        option_button(selected: rpe == "8.5", (rpe))
                    }
                )
            )
        }
        .boxed()
    },
}];
