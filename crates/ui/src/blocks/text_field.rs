//! `text_field`: a labelled text input with an optional description and error.

use topcoat::{
    Result,
    context::Cx,
    view::{Attributes, View, ViewExt as _, attributes, component, element_id, view},
};

use crate::{
    components::{
        field::{field, field_description, field_error, field_label},
        input::input,
    },
    examples::Example,
};

/// A labelled `<input>`. `attrs` go on the input: its `name`, `type`, `value`,
/// `autocomplete` and so on. With an `error`, the input is marked invalid and
/// the message shows below it.
#[component]
pub async fn text_field(
    cx: &Cx,
    #[into] label: String,
    #[default] description: Option<String>,
    #[default] error: Option<String>,
    #[default] attrs: Attributes,
) -> Result<impl View> {
    let id = element_id(cx);
    let description_id = description.as_ref().map(|_| element_id(cx));
    let error_id = error.as_ref().map(|_| element_id(cx));
    let described_by = super::described_by([description_id.as_deref(), error_id.as_deref()]);
    Ok(view! {
        field(
            field_label(attrs: attributes! { for=(&id) }, (label))
            input(attrs: attributes! {
                id=(&id)
                aria-invalid=(error.is_some().then_some("true"))
                aria-describedby=(described_by)
                (attrs)
            })
            if let (Some(description), Some(description_id)) = (description, description_id) {
                field_description(attrs: attributes! { id=(description_id) }, (description))
            }
            if let (Some(error), Some(error_id)) = (error, error_id) {
                field_error(attrs: attributes! { id=(error_id) }, (error))
            }
        )
    })
}

pub(crate) const EXAMPLES: &[Example] = &[
    Example {
        component: "text-field",
        name: "default",
        render: |cx| {
            view! {
                text_field(
                    label: "Email",
                    attrs: attributes! { name="email" type="email" value="me@example.com" },
                )
            }
            .boxed()
        },
    },
    Example {
        component: "text-field",
        name: "with-description",
        render: |cx| {
            view! {
                text_field(
                    label: "Invite code",
                    description: Some("8 letters and digits, from the admin.".to_owned()),
                    attrs: attributes! { name="invite" },
                )
            }
            .boxed()
        },
    },
    Example {
        component: "text-field",
        name: "error",
        render: |cx| {
            view! {
                text_field(
                    label: "Invite code",
                    description: Some("8 letters and digits, from the admin.".to_owned()),
                    error: Some("That invite code isn't valid".to_owned()),
                    attrs: attributes! { name="invite" value="ABCD2345" },
                )
            }
            .boxed()
        },
    },
];
