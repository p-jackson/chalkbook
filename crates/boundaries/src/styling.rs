//! [`Rule::NoStylingInWeb`]: `web` composes `ui` components and plain HTML
//! elements, and never styles anything (ADR 0003). No `class` or `style`
//! attribute (including `:class` bindings and inside `attributes!`), no `class!`,
//! and no `<style>` or `<script>` element.

use proc_macro2::TokenTree;
use syn::visit::{self, Visit};

use crate::{
    Rule, SourceFile, Violation,
    scan::{is_ident, is_lone_equals, is_punct, last_segment, line, sequences},
};

const FIX: &str = "move the styling into a ui component (a layout primitive or block) and \
                   compose that here; web uses plain elements and ui components only";

pub(crate) fn check(source: &SourceFile) -> Vec<Violation> {
    let mut visitor = Visitor {
        source,
        found: Vec::new(),
    };
    visitor.visit_file(&source.ast);
    visitor.found
}

struct Visitor<'a> {
    source: &'a SourceFile,
    found: Vec<Violation>,
}

impl Visitor<'_> {
    fn report(&mut self, line: usize, problem: &str) {
        self.found.push(Violation {
            file: self.source.path.clone(),
            line,
            rule: Rule::NoStylingInWeb,
            problem: problem.to_owned(),
            fix: FIX,
        });
    }
}

impl<'ast> Visit<'ast> for Visitor<'_> {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if last_segment(&mac.path).as_deref() == Some("class") {
            let line = mac
                .path
                .segments
                .first()
                .map_or(0, |s| s.ident.span().start().line);
            self.report(line, "`class!` in web");
        }
        sequences(&mac.tokens, &mut |trees| {
            for (index, tree) in trees.iter().enumerate() {
                let TokenTree::Ident(ident) = tree else {
                    continue;
                };
                let previous = index.checked_sub(1).and_then(|i| trees.get(i));
                let next = trees.get(index + 1);
                let is_attribute_name = (ident == "class" || ident == "style")
                    && is_lone_equals(trees, index + 1)
                    // `data-class=` is another attribute; `let style =` is a binding.
                    && !is_punct(previous, '-')
                    && !is_ident(previous, "let")
                    && !is_ident(previous, "mut");
                if is_attribute_name {
                    self.report(line(tree), &format!("`{ident}` attribute in web"));
                } else if ident == "class" && is_punct(next, '!') {
                    self.report(line(tree), "`class!` in web");
                } else if (ident == "style" || ident == "script") && is_punct(previous, '<') {
                    self.report(line(tree), &format!("`<{ident}>` element in web"));
                }
            }
        });
        visit::visit_macro(self, mac);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Rule, check_snippet};

    fn lines(snippet: &str) -> Vec<usize> {
        check_snippet("crates/web/src/app.rs", snippet)
            .into_iter()
            .filter(|violation| violation.rule == Rule::NoStylingInWeb)
            .map(|violation| violation.line)
            .collect()
    }

    #[test]
    fn class_and_style_attributes_are_reported() {
        let snippet = r#"
fn page() {
    view! {
        <main class="p-4">
            <p style="color: red">"Hi"</p>
            <p class=(classes)>"Hi"</p>
        </main>
    }
}"#;
        assert_eq!(lines(snippet), [4, 5, 6]);
    }

    #[test]
    fn runtime_class_bindings_are_reported() {
        let snippet = r"
fn page() {
    view! { <div :class=$(if open { CLOSED } else { OPEN })></div> }
}";
        assert_eq!(lines(snippet), [3]);
    }

    #[test]
    fn class_passed_through_attributes_is_reported() {
        let snippet = r#"
fn page() {
    view! {
        button(attrs: attributes! { class="w-full" }, "Save")
    }
}"#;
        assert_eq!(lines(snippet), [4]);
    }

    #[test]
    fn the_class_macro_is_reported_inside_and_outside_views() {
        let snippet = r#"
fn page() {
    let classes = class!("p-4");
    view! { <p class=(topcoat::view::class!("m-2"))>"x"</p> }
}"#;
        // Line 4 has both the attribute and the macro.
        assert_eq!(lines(snippet), [3, 4, 4]);
    }

    #[test]
    fn style_and_script_elements_are_reported() {
        let snippet = r#"
fn page() {
    view! {
        <style>"p { color: red }"</style>
        <script>"alert(1)"</script>
    }
}"#;
        assert_eq!(lines(snippet), [4, 5]);
    }

    #[test]
    fn plain_markup_and_lookalikes_are_fine() {
        let snippet = r#"
fn page() {
    view! {
        <main data-class="x" aria-label="style">
            <h1>"class=" (title)</h1>
            let style = 1;
            if class == style { <p>"Same"</p> }
            set_box(class: Class::Primary)
        </main>
    }
}"#;
        assert_eq!(lines(snippet), Vec::<usize>::new());
    }

    #[test]
    fn the_rule_applies_only_to_web() {
        let snippet = r#"fn c() { view! { <p class="p-4">"x"</p> } }"#;
        assert_eq!(
            check_snippet("crates/ui/src/blocks/card.rs", snippet),
            Vec::<crate::Violation>::new()
        );
    }
}
