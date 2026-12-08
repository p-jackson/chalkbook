use topcoat::{
    Result,
    context::Cx,
    view::{Child, View, ViewExt as _, class, component, view},
};

use super::Gap;
use crate::examples::{Example, placeholder};

/// Lays its children out two to a line, each half the width, `gap` apart.
#[component]
pub async fn columns(
    cx: &Cx,
    #[default(Gap::Sm)] gap: Gap,
    #[default] child: Child<'_>,
) -> Result<impl View> {
    Ok(view! {
        <div class=(class!("grid grid-cols-2", gap.class()))>(child)</div>
    })
}

pub(super) const EXAMPLES: &[Example] = &[Example {
    component: "columns",
    name: "default",
    render: |cx| {
        view! {
            columns(
                placeholder(label: "First")
                placeholder(label: "Second")
                placeholder(label: "Third")
            )
        }
        .boxed()
    },
}];
