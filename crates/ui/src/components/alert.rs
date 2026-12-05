use topcoat::{
    Result,
    context::Cx,
    view::{Attributes, Child, StaticClass, View, ViewExt as _, class, component, view},
};

use crate::{examples::Example, layout::stack::stack};

/// The visual style of an [`alert`].
///
/// [`Default`] is `AlertVariant::Neutral`, used when no variant is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertVariant {
    /// A plain alert for informational notices.
    #[default]
    Neutral,
    /// A destructive-colored alert for errors and failures.
    Destructive,
}

impl AlertVariant {
    /// Classes for the variant's border and text colors.
    fn classes(self) -> StaticClass {
        match self {
            Self::Neutral => class!("border-border text-foreground"),
            Self::Destructive => class!("border-destructive/50 text-destructive"),
        }
    }
}

/// Classes for the alert layout.
///
/// Changed from the registry's copy: its grid had an icon column sized with
/// arbitrary values (`grid-cols-[0_1fr]`), which the theme-tokens rule forbids
/// (ADR 0003), and nothing here uses icons yet.
const BASE: StaticClass =
    class!("flex w-full flex-col gap-1 rounded-lg border bg-background px-4 py-3 text-sm",);

/// A notice displayed within the page.
///
/// Use `variant` to choose its style. Pass an `alert_title` and an
/// `alert_description`, or plain text, as children. `attrs` are forwarded to
/// the `<div>`, with extra classes added to its classes.
///
/// ```ignore
/// view! {
///     alert(
///         variant: AlertVariant::Destructive,
///         alert_title("Build failed")
///         alert_description("The last deploy did not finish.")
///     )
/// }
/// ```
#[component]
pub async fn alert(
    cx: &Cx,
    /// The visual style of the notice.
    #[default]
    variant: AlertVariant,
    /// Extra attributes for the `<div>` element.
    #[default]
    mut attrs: Attributes,
    /// The alert's icon, title, and description.
    #[default]
    child: Child<'_>,
) -> Result<impl View> {
    // `role="alert"` is deliberately absent: it interrupts a screen reader
    // the moment the element appears, which suits a message arriving during
    // the visit, not one rendered with the page. Pass it among the `attrs`
    // where that is what you want.
    Ok(view! {
        <div class=(class!(BASE, variant.classes(), attrs.remove("class"))) (attrs)>
            (child)
        </div>
    })
}

/// The heading of an alert.
#[component]
pub async fn alert_title(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <p
            class=(class!(
                "font-medium tracking-tight",
                attrs.remove("class"),
            ))
            (attrs)
        >
            (child)
        </p>
    })
}

/// Text that explains the alert and any action the reader should take.
#[component]
pub async fn alert_description(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div
            class=(class!(
                "text-sm text-muted-foreground",
                attrs.remove("class"),
            ))
            (attrs)
        >
            (child)
        </div>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[Example {
    component: "alert",
    name: "variants",
    render: |cx| {
        view! {
            stack(
                alert(
                    alert_title("Invites last 14 days")
                    alert_description("Ask the admin for a new one if yours has expired.")
                )
                alert(variant: AlertVariant::Destructive, "Email or password is incorrect")
            )
        }
        .boxed()
    },
}];
