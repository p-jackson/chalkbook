//! [`Rule::UiImportsOnlyModel`]: `ui` may use `domain::model` and nothing else
//! from `domain`. Computations (e1RM, Backoff, Last Time) are free functions in
//! other `domain` modules, so components can't compute; pages do, and pass the
//! results in as props (ADR 0003).

use proc_macro2::TokenTree;
use syn::visit::{self, Visit};

use crate::{
    Rule, SourceFile, Violation,
    scan::{is_path_separator, line, sequences},
};

const FIX: &str = "take the computed value as a prop and let the page in web call the domain \
                   function; ui may import only domain::model";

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
    fn report(&mut self, line: usize, path: &str) {
        self.found.push(Violation {
            file: self.source.path.clone(),
            line,
            rule: Rule::UiImportsOnlyModel,
            problem: format!("`{path}` in ui"),
            fix: FIX,
        });
    }
}

impl<'ast> Visit<'ast> for Visitor<'_> {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let line = item.use_token.span.start().line;
        if let syn::UseTree::Path(path) = &item.tree
            && path.ident == "domain"
        {
            for rest in after_domain(&path.tree) {
                if rest != "model" {
                    self.report(line, &format!("domain::{rest}"));
                }
            }
        } else if let syn::UseTree::Name(name) = &item.tree
            && name.ident == "domain"
        {
            self.report(line, "domain");
        } else if let syn::UseTree::Rename(rename) = &item.tree
            && rename.ident == "domain"
            // `use domain as _;` only keeps the dependency; nothing can be reached through it.
            && rename.rename != "_"
        {
            self.report(line, "domain");
        }
        visit::visit_item_use(self, item);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let mut segments = path.segments.iter();
        if let (Some(first), Some(second)) = (segments.next(), segments.next())
            && first.ident == "domain"
            && second.ident != "model"
        {
            self.report(
                first.ident.span().start().line,
                &format!("domain::{}", second.ident),
            );
        }
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        sequences(&mac.tokens, &mut |trees| {
            for (index, tree) in trees.iter().enumerate() {
                if matches!(tree, TokenTree::Ident(ident) if ident == "domain")
                    && is_path_separator(trees, index + 1)
                    && let Some(TokenTree::Ident(next)) = trees.get(index + 3)
                    && next != "model"
                {
                    self.report(line(tree), &format!("domain::{next}"));
                }
            }
        });
        visit::visit_macro(self, mac);
    }
}

/// The first segment of each path a `use domain::…` tree imports. `*` and a
/// renamed or bare `self` count as the whole crate.
fn after_domain(tree: &syn::UseTree) -> Vec<String> {
    match tree {
        syn::UseTree::Path(path) => vec![path.ident.to_string()],
        syn::UseTree::Name(name) => vec![name.ident.to_string()],
        syn::UseTree::Rename(rename) => vec![rename.ident.to_string()],
        syn::UseTree::Glob(_) => vec!["*".to_owned()],
        syn::UseTree::Group(group) => group.items.iter().flat_map(after_domain).collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{Rule, check_snippet};

    fn problems(snippet: &str) -> Vec<String> {
        check_snippet("crates/ui/src/blocks/set_box.rs", snippet)
            .into_iter()
            .filter(|violation| violation.rule == Rule::UiImportsOnlyModel)
            .map(|violation| format!("{}: {}", violation.line, violation.problem))
            .collect()
    }

    #[test]
    fn model_imports_and_paths_are_fine() {
        let snippet = r"
use domain::model::{SessionId, UserId};
use domain::{model, model::Instant};
use domain::model as m;
use domain as _;
fn set_box(id: domain::model::SetId) {
    view! { (domain::model::Load::grams(5)) }
}";
        assert_eq!(problems(snippet), Vec::<String>::new());
    }

    #[test]
    fn other_domain_modules_are_reported() {
        let snippet = r"
use domain::e1rm::estimate;
use domain::{model::Load, backoff};
use domain::*;
use domain;
fn set_box() {
    let x = domain::history::last_time(a, b);
    view! { (domain::e1rm::estimate(load, reps)) }
}";
        assert_eq!(
            problems(snippet),
            [
                "2: `domain::e1rm` in ui",
                "3: `domain::backoff` in ui",
                "4: `domain::*` in ui",
                "5: `domain` in ui",
                "7: `domain::history` in ui",
                "8: `domain::e1rm` in ui",
            ]
        );
    }

    #[test]
    fn the_rule_applies_only_to_ui() {
        let snippet = "use domain::e1rm::estimate;";
        assert_eq!(
            check_snippet("crates/web/src/app.rs", snippet),
            Vec::<crate::Violation>::new()
        );
    }
}
