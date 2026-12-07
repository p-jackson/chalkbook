use topcoat::{
    Result,
    context::Cx,
    view::{View, ViewExt as _, attributes, component, view},
};

use crate::{
    components::{
        button::{ButtonVariant, button},
        input::input,
    },
    examples::Example,
};

/// A search box with a Search button. It's a GET form to `action` with what was
/// typed as `q`, so it works with the phone keyboard's search key too.
#[component]
pub async fn search_form(
    cx: &Cx,
    #[into] label: String,
    #[into] action: String,
    #[into] query: String,
) -> Result<impl View> {
    Ok(view! {
        <form method="get" action=(action) role="search" class="flex items-center gap-2">
            input(attrs: attributes! {
                type="search"
                name="q"
                value=(query)
                aria-label=(&label)
                placeholder=(&label)
                maxlength="100"
                autocomplete="off"
                autocapitalize="words"
                enterkeyhint="search"
            })
            button(
                variant: ButtonVariant::Outline,
                attrs: attributes! { type="submit" class="h-11" },
                "Search"
            )
        </form>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "search-form",
        name: "empty",
        render: |cx| {
            view! { search_form(label: "Search or create", action: "#search", query: "") }.boxed()
        },
    },
    Example {
        component: "search-form",
        name: "filled",
        render: |cx| {
            view! { search_form(label: "Search or create", action: "#search", query: "Squat") }
                .boxed()
        },
    },
];
