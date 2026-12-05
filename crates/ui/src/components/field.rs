//! A form control with its label, description and error.
//!
//! Trimmed from the registry's copy to the parts Chalkbook uses: no
//! `field_set`, `field_legend`, `field_group`, `field_content`, `field_title`
//! or `field_separator`, and only the vertical orientation.

use topcoat::{
    Result,
    context::Cx,
    view::{Attributes, Child, View, ViewExt as _, attributes, class, component, element_id, view},
};

use super::{input::input, label::label};
use crate::examples::Example;

/// A control and its label, description, and optional error message, stacked.
///
/// Compose it with existing inputs or other controls. Set `for` on
/// [`field_label`] to the control's `id`, and connect descriptions and errors
/// through the control's `aria-describedby`. Set `aria-invalid` to `"true"` on
/// an invalid control; the field then colors its label too. Validation and the
/// visibility of error messages belong to the caller. Attributes are forwarded
/// to the wrapper and classes are appended.
#[component]
pub async fn field(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div
            role="group"
            data-slot="field"
            class=(class!("group/field flex min-w-0 flex-col gap-2", attrs.remove("class")))
            (attrs)
        >
            (child)
        </div>
    })
}

/// A [`label`] that follows its field's disabled and invalid states.
///
/// Pass `for` to associate the label with a control's `id`.
#[component]
pub async fn field_label(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        label(
            attrs: attributes! {
                data-slot="field-label"
                class=(class!(
                    "leading-snug group-has-[:disabled]/field:opacity-50",
                    "group-has-[[aria-invalid=true]]/field:text-destructive",
                    "group-data-[invalid=true]/field:text-destructive",
                    attrs.remove("class"),
                ))
                (attrs)
            },
            (child)
        )
    })
}

/// Supporting text. Give it an `id` referenced by the control's `aria-describedby`.
#[component]
pub async fn field_description(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <p
            class=(class!(
                "text-sm leading-relaxed text-muted-foreground [&_a]:underline [&_a]:underline-offset-4",
                attrs.remove("class"),
            ))
            (attrs)
        >
            (child)
        </p>
    })
}

/// An error message for a field.
///
/// Render it only when there is an error. Give it an `id` referenced by the
/// control's `aria-describedby`, and set `aria-invalid="true"` on the control.
#[component]
pub async fn field_error(
    cx: &Cx,
    #[default] mut attrs: Attributes,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <p
            data-slot="field-error"
            class=(class!("text-sm text-destructive", attrs.remove("class")))
            (attrs)
        >
            (child)
        </p>
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "field",
        name: "with-description",
        render: |cx| {
            let id = element_id(cx);
            let description = element_id(cx);
            view! {
                field(
                    field_label(attrs: attributes! { for=(&id) }, "Email")
                    input(attrs: attributes! { id=(&id) type="email" aria-describedby=(&description) })
                    field_description(attrs: attributes! { id=(&description) }, "The address you log in with.")
                )
            }
            .boxed()
        },
    },
    Example {
        component: "field",
        name: "invalid",
        render: |cx| {
            let id = element_id(cx);
            let error = element_id(cx);
            view! {
                field(
                    field_label(attrs: attributes! { for=(&id) }, "Email")
                    input(attrs: attributes! {
                        id=(&id)
                        type="email"
                        value="me@example"
                        aria-invalid="true"
                        aria-describedby=(&error)
                    })
                    field_error(attrs: attributes! { id=(&error) }, "Enter an email address like name@example.com")
                )
            }
            .boxed()
        },
    },
];
