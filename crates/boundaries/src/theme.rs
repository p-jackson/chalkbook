//! [`Rule::ThemeTokensOnly`]: even inside `ui`, classes use theme tokens only.
//! No raw palette colours (`text-red-500`, `bg-black/50`) and no arbitrary values
//! (`bg-[#f00]`, `w-[137px]`). Arbitrary *variants* (`[&>svg]:size-4`,
//! `data-[state=open]:…`) select elements rather than set values, so they're
//! fine, and so is `w-(--sidebar-width)`, which reads a CSS variable.
//!
//! Every string literal in `ui`'s code is checked, inside macros too, but not doc
//! comments.

use syn::visit::{self, Visit};

use crate::{Rule, SourceFile, Violation, scan::string_literals};

const FIX: &str = "use a theme token (bg-primary, text-muted-foreground, border-border, …) or \
                   Tailwind's scale (w-4, gap-2); for a new colour or size, add a token to \
                   crates/ui/styles.css";

const PALETTE: [&str; 22] = [
    "slate", "gray", "zinc", "neutral", "stone", "red", "orange", "amber", "yellow", "lime",
    "green", "emerald", "teal", "cyan", "sky", "blue", "indigo", "violet", "purple", "fuchsia",
    "pink", "rose",
];
const SHADES: [&str; 11] = [
    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
];

pub(crate) fn check(source: &SourceFile) -> Vec<Violation> {
    let mut visitor = Visitor {
        strings: Vec::new(),
    };
    visitor.visit_file(&source.ast);
    let mut found = Vec::new();
    for (text, line) in visitor.strings {
        for class in text.split_whitespace() {
            if let Some(problem) = problem(class) {
                found.push(Violation {
                    file: source.path.clone(),
                    line,
                    rule: Rule::ThemeTokensOnly,
                    problem: format!("`{class}` {problem}"),
                    fix: FIX,
                });
            }
        }
    }
    found
}

struct Visitor {
    strings: Vec<(String, usize)>,
}

impl<'ast> Visit<'ast> for Visitor {
    // Doc comments are attributes, and no attribute holds classes.
    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {}

    fn visit_lit_str(&mut self, lit: &'ast syn::LitStr) {
        self.strings.push((lit.value(), lit.span().start().line));
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.strings.extend(string_literals(&mac.tokens));
        visit::visit_macro(self, mac);
    }
}

/// What's wrong with `class`, if anything.
fn problem(class: &str) -> Option<&'static str> {
    let utility = utility(class);
    if utility.contains('[') {
        return Some("is an arbitrary value");
    }
    let color = utility.split('/').next().unwrap_or(utility);
    let parts: Vec<&str> = color.split('-').collect();
    match parts.as_slice() {
        [.., name, shade] if PALETTE.contains(name) && SHADES.contains(shade) => {
            Some("is a raw palette colour")
        }
        [_, .., last] if *last == "black" || *last == "white" => Some("is a raw palette colour"),
        _ => None,
    }
}

/// The utility part of `class`: after its variants (`md:hover:`), without
/// `!` (important) or `-` (negative).
fn utility(class: &str) -> &str {
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, ch) in class.char_indices() {
        match ch {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            ':' if depth == 0 => start = index + ch.len_utf8(),
            _ => {}
        }
    }
    class
        .get(start..)
        .unwrap_or(class)
        .trim_start_matches(['!', '-'])
        .trim_end_matches('!')
}

#[cfg(test)]
mod tests {
    use super::problem;
    use crate::{Rule, check_snippet};

    #[test]
    fn raw_palette_colours_are_reported() {
        for class in [
            "text-red-500",
            "bg-slate-50",
            "border-x-emerald-950",
            "hover:bg-blue-600/80",
            "bg-black/50",
            "text-white",
            "!fill-rose-400",
        ] {
            assert_eq!(problem(class), Some("is a raw palette colour"), "{class}");
        }
    }

    #[test]
    fn arbitrary_values_are_reported() {
        for class in [
            "bg-[#ff0000]",
            "w-[137px]",
            "md:grid-cols-[1rem_1fr]",
            "[transition:opacity_200ms]",
            "-translate-x-[3px]",
        ] {
            assert_eq!(problem(class), Some("is an arbitrary value"), "{class}");
        }
    }

    #[test]
    fn tokens_scales_and_arbitrary_variants_are_fine() {
        for class in [
            "bg-primary",
            "text-muted-foreground",
            "border-border",
            "bg-foreground/5",
            "w-4",
            "gap-2",
            "-translate-x-full",
            "[&>svg]:size-4",
            "data-[state=open]:opacity-100",
            "has-[:disabled]:opacity-50",
            "w-(--sidebar-width)",
            "text-transparent",
            "Red",
            "white",
            "e1rm",
        ] {
            assert_eq!(problem(class), None, "{class}");
        }
    }

    #[test]
    fn strings_in_code_and_macros_are_checked_but_doc_comments_are_not() {
        let snippet = r#"
/// Never use `text-red-500` here.
fn badge() {
    let base = "inline-flex bg-primary";
    let bad = class!("rounded-md", "text-red-500");
    view! { <span class="p-2 w-[13px]">"x"</span> }
}"#;
        let lines: Vec<usize> = check_snippet("crates/ui/src/components/badge.rs", snippet)
            .into_iter()
            .filter(|violation| violation.rule == Rule::ThemeTokensOnly)
            .map(|violation| violation.line)
            .collect();
        assert_eq!(lines, [5, 6]);
    }
}
