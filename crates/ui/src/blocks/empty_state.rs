//! `empty_state`: what a list or page shows before there's anything in it.

use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, component, view},
};

use crate::examples::Example;

/// A dashed panel with a `title` saying what's missing and a `description` of
/// what will appear there. Children go below, for an action.
#[component]
pub async fn empty_state(
    cx: &Cx,
    #[into] title: String,
    #[into] description: String,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class="flex flex-col items-center gap-2 rounded-xl border border-dashed border-border px-6 py-12 text-center">
            <h2 class="text-base font-semibold">(title)</h2>
            <p class="max-w-xs text-sm leading-relaxed text-muted-foreground">(description)</p>
            (child)
        </div>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "empty-state",
    name: "default",
    render: |cx| {
        view! {
            empty_state(
                title: "No Sessions yet",
                description: "Every Session you log shows up here, newest first.",
            )
        }
        .boxed()
    },
}];
