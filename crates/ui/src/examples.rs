use topcoat::{
    Result,
    context::Cx,
    view::{BoxView, Child, View, component, view},
};

/// One named example of a component.
pub struct Example {
    /// The component's name, as it is called in `view!` but kebab-cased
    /// (`text_field` is `text-field`).
    pub component: &'static str,
    /// What this example shows, unique within its component. Kebab case, since
    /// it becomes part of a URL and a baseline's file name.
    pub name: &'static str,
    /// Renders the example.
    pub render: for<'a> fn(&'a Cx) -> BoxView<'a>,
}

impl Example {
    /// `component/name`, unique across the catalog.
    pub fn id(&self) -> String {
        format!("{}/{}", self.component, self.name)
    }
}

/// Every example, grouped by component.
pub fn all() -> impl Iterator<Item = &'static Example> {
    crate::layout::examples()
        .chain(crate::components::examples())
        .chain(crate::text::EXAMPLES)
        .chain(crate::blocks::examples())
        .chain(crate::shell::examples())
}

/// Finds an example by its component and name.
pub fn find(component: &str, name: &str) -> Option<&'static Example> {
    all().find(|example| example.component == component && example.name == name)
}

#[component]
pub(crate) async fn placeholder(cx: &Cx, #[into] label: String) -> Result<impl View> {
    Ok(view! {
        <div class="rounded-md border border-border bg-card px-3 py-2 text-sm text-card-foreground">
            (label)
        </div>
    })
}

#[component]
pub(crate) async fn screen_frame(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
    Ok(view! {
        <div class="h-dvh translate-0 overflow-hidden">(child)</div>
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn example_ids_are_unique() {
        let mut seen = HashSet::new();
        for example in all() {
            assert!(
                seen.insert(example.id()),
                "{} is listed twice",
                example.id()
            );
        }
    }

    #[test]
    fn names_are_kebab_case() {
        for example in all() {
            for part in [example.component, example.name] {
                assert!(
                    !part.is_empty()
                        && part
                            .chars()
                            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-'),
                    "{} isn't kebab case",
                    example.id()
                );
            }
        }
    }

    #[test]
    fn every_layout_primitive_has_an_example() {
        for component in ["screen", "stack", "row", "columns", "section"] {
            assert!(
                all().any(|example| example.component == component),
                "{component} has no example"
            );
        }
    }
}
