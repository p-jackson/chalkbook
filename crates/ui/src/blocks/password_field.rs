//! `password_field`: a labelled password input with a Show/Hide toggle.

use topcoat::{
    Result,
    context::Cx,
    runtime::{Event, signal},
    view::{Attributes, View, ViewExt as _, attributes, component, element_id, view},
};

use crate::{
    components::{
        button::{ButtonSize, ButtonVariant, button},
        field::{field, field_description, field_error, field_label},
        input::input,
    },
    examples::Example,
};

/// A labelled password `<input>` with a button that shows what's typed. Whether
/// it's shown is purely visual, so the signal stays inside the component
/// (crate conventions, #12, rule 4) and never reaches the server. `attrs` go on
/// the input: its `name`, `autocomplete` and so on, but not `type`.
#[component]
pub async fn password_field(
    cx: &Cx,
    #[into] label: String,
    #[default] description: Option<String>,
    #[default] error: Option<String>,
    #[default] attrs: Attributes,
) -> Result<impl View> {
    let shown = signal(cx, || false);
    let id = element_id(cx);
    let description_id = description.as_ref().map(|_| element_id(cx));
    let error_id = error.as_ref().map(|_| element_id(cx));
    let described_by = super::described_by([description_id.as_deref(), error_id.as_deref()]);
    Ok(view! {
        field(
            field_label(attrs: attributes! { for=(&id) }, (label))
            <div class="relative">
                input(attrs: attributes! {
                    id=(&id)
                    class="pr-20"
                    :type=$(if shown.get() { "text" } else { "password" })
                    autocapitalize="none"
                    autocorrect="off"
                    spellcheck="false"
                    aria-invalid=(error.is_some().then_some("true"))
                    aria-describedby=(described_by)
                    (attrs)
                })
                button(
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="absolute top-1.5 right-1.5"
                        aria-controls=(&id)
                        @click=$(|_e: Event| shown.set(!shown.get()))
                    },
                    $(if shown.get() { "Hide" } else { "Show" })
                )
            </div>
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
        component: "password-field",
        name: "default",
        render: |cx| {
            view! {
                password_field(
                    label: "Password",
                    attrs: attributes! { name="password" value="correct horse" },
                )
            }
            .boxed()
        },
    },
    Example {
        component: "password-field",
        name: "error",
        render: |cx| {
            view! {
                password_field(
                    label: "Password",
                    description: Some("At least 8 characters.".to_owned()),
                    error: Some("Password must be at least 8 characters".to_owned()),
                    attrs: attributes! { name="password" value="short" },
                )
            }
            .boxed()
        },
    },
];
