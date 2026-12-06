//! `back_button`: the round up-link beside the tab bar on drill-down pages.

use topcoat::{
    Result,
    context::Cx,
    icon::icon,
    view::{View, ViewExt as _, attributes, class, component, view},
};

use super::BackLink;
use crate::examples::Example;

/// A round link showing a back arrow, the same height as the
/// [`tab_bar`](super::tab_bar::tab_bar). It's a plain link, so it works
/// without JS and in Home Screen mode, which has no browser back button.
#[component]
pub async fn back_button(cx: &Cx, back: BackLink) -> Result<impl View> {
    Ok(view! {
        <a
            href=(back.href)
            aria-label=(back.label)
            class=(class!(
                "flex size-16 flex-none items-center justify-center rounded-full border border-border",
                "bg-card/85 text-foreground shadow-float backdrop-blur-md transition-colors",
                "outline-none hover:bg-card focus-visible:ring-2 focus-visible:ring-ring",
            ))
        >
            icon(data: crate::icons::CHEVRON_LEFT, attrs: attributes! { class="size-7" })
        </a>
    })
}

pub(super) const EXAMPLES: &[Example] = &[Example {
    component: "back-button",
    name: "default",
    render: |cx| {
        view! {
            back_button(back: BackLink { href: "#today".to_owned(), label: "Back to Today".to_owned() })
        }
        .boxed()
    },
}];
