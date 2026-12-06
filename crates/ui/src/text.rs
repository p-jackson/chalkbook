//! Text that isn't a heading or a control: notes and links within them.

use topcoat::{
    Result,
    context::Cx,
    view::{Attributes, Child, View, ViewExt as _, attributes, class, component, view},
};

use crate::examples::Example;

/// A small paragraph of secondary text, such as a hint below a form.
#[component]
pub async fn note(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
    Ok(view! {
        <p class="text-sm leading-relaxed text-muted-foreground">(child)</p>
    })
}

/// A link within text. Pass `href` and any other attributes in `attrs`.
#[component]
pub async fn text_link(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <a
            class=(class!(
                "font-medium text-foreground underline underline-offset-4",
                "hover:text-foreground/80 focus-visible:ring-2 focus-visible:ring-ring",
                "rounded-sm outline-none",
                attrs.remove("class"),
            ))
            (attrs)
        >
            (child)
        </a>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "note",
        name: "default",
        render: |cx| {
            view! {
                note("Forgot your password? Contact the admin to reset it.")
            }
            .boxed()
        },
    },
    Example {
        component: "text-link",
        name: "in-a-note",
        render: |cx| {
            view! {
                note(
                    "Already have an account? "
                    text_link(attrs: attributes! { href="#" }, "Log in")
                )
            }
            .boxed()
        },
    },
];
