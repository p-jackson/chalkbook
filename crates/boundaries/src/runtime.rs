//! [`Rule::RuntimeEndpointGuard`]: shard and procedure endpoints skip page and
//! layout guards and take untrusted input (ADR 0004). So every `#[shard]` and
//! `#[procedure]`:
//!
//! - starts with the auth guard, `require_user(cx)`, as its first statement;
//! - declares an explicit, stable path (`#[shard("/shards/…")]`,
//!   `#[procedure("/rpc/…")]`), so a page left open across a deploy still works.

use proc_macro2::TokenTree;
use syn::visit::{self, Visit};

use crate::{Rule, SourceFile, Violation, scan::last_segment};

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

impl<'ast> Visit<'ast> for Visitor<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        for attr in &item.attrs {
            let (kind, prefix) = match last_segment(attr.path()).as_deref() {
                Some("shard") => ("#[shard]", "/shards/"),
                Some("procedure") => ("#[procedure]", "/rpc/"),
                _ => continue,
            };
            let line = item.sig.ident.span().start().line;
            let name = &item.sig.ident;

            if !attribute_string(attr).is_some_and(|path| path.starts_with(prefix)) {
                self.found.push(Violation {
                    file: self.source.path.clone(),
                    line,
                    rule: Rule::RuntimeEndpointGuard,
                    problem: format!("{kind} `{name}` has no explicit `{prefix}…` path"),
                    fix: "pass a stable absolute path to the attribute, e.g. \
                          #[shard(\"/shards/session-overview\")] or #[procedure(\"/rpc/save-set\")], \
                          so open pages survive a deploy",
                });
            }
            if !item.block.stmts.first().is_some_and(is_auth_guard) {
                self.found.push(Violation {
                    file: self.source.path.clone(),
                    line,
                    rule: Rule::RuntimeEndpointGuard,
                    problem: format!("{kind} `{name}` doesn't start with `require_user(cx)`"),
                    fix: "make the first statement `let user = require_user(cx).await?;`: \
                          layout guards don't run for shard and procedure endpoints",
                });
            }
        }
        visit::visit_item_fn(self, item);
    }
}

/// `let … = require_user(cx)…;` or `require_user(cx)…;`, allowing `.await` and `?`.
fn is_auth_guard(stmt: &syn::Stmt) -> bool {
    let expr = match stmt {
        syn::Stmt::Local(local) => match &local.init {
            Some(init) => &*init.expr,
            None => return false,
        },
        syn::Stmt::Expr(expr, _) => expr,
        syn::Stmt::Item(_) | syn::Stmt::Macro(_) => return false,
    };
    let mut expr = expr;
    loop {
        if let syn::Expr::Try(inner) = expr {
            expr = &inner.expr;
        } else if let syn::Expr::Await(inner) = expr {
            expr = &inner.base;
        } else if let syn::Expr::Paren(inner) = expr {
            expr = &inner.expr;
        } else if let syn::Expr::Call(call) = expr {
            let calls_guard = matches!(&*call.func, syn::Expr::Path(path)
                if last_segment(&path.path).as_deref() == Some("require_user"));
            let passes_cx = matches!(call.args.first(), Some(syn::Expr::Path(arg))
                if arg.path.is_ident("cx"));
            return calls_guard && passes_cx;
        } else {
            return false;
        }
    }
}

/// The first string literal among an attribute's arguments.
fn attribute_string(attr: &syn::Attribute) -> Option<String> {
    let syn::Meta::List(list) = &attr.meta else {
        return None;
    };
    list.tokens.clone().into_iter().find_map(|tree| {
        let TokenTree::Literal(literal) = tree else {
            return None;
        };
        let Ok(syn::Lit::Str(string)) = syn::parse_str::<syn::Lit>(&literal.to_string()) else {
            return None;
        };
        Some(string.value())
    })
}

#[cfg(test)]
mod tests {
    use crate::{Rule, check_snippet};

    fn problems(snippet: &str) -> Vec<String> {
        check_snippet("crates/web/src/app/sessions/id.rs", snippet)
            .into_iter()
            .filter(|violation| violation.rule == Rule::RuntimeEndpointGuard)
            .map(|violation| format!("{}: {}", violation.line, violation.problem))
            .collect()
    }

    #[test]
    fn guarded_endpoints_with_stable_paths_pass() {
        let snippet = r#"
#[shard("/shards/session-overview")]
async fn overview(cx: &Cx, session: SessionId) -> Result<impl View> {
    let user = require_user(cx).await?;
    Ok(view! { "…" })
}

#[procedure("/rpc/save-set")]
async fn save_set(cx: &Cx, draft: SetDraft) -> Result<()> {
    let _ = crate::auth::require_user(cx)?;
    Ok(())
}

#[topcoat::runtime::procedure("/rpc/ping")]
async fn ping(cx: &Cx) -> Result<()> {
    require_user(cx).await?;
    Ok(())
}"#;
        assert_eq!(problems(snippet), Vec::<String>::new());
    }

    #[test]
    fn a_missing_or_late_guard_is_reported() {
        let snippet = r#"
#[shard("/shards/overview")]
async fn overview(cx: &Cx) -> Result<impl View> {
    let session = load(cx).await?;
    let user = require_user(cx).await?;
    Ok(view! { "…" })
}

#[procedure("/rpc/save-set")]
async fn save_set(cx: &Cx) -> Result<()> {
    Ok(())
}

#[procedure("/rpc/other")]
async fn other(cx: &Cx, other_cx: &Cx) -> Result<()> {
    require_user(other_cx).await?;
    Ok(())
}"#;
        assert_eq!(
            problems(snippet),
            [
                "3: #[shard] `overview` doesn't start with `require_user(cx)`",
                "10: #[procedure] `save_set` doesn't start with `require_user(cx)`",
                "15: #[procedure] `other` doesn't start with `require_user(cx)`",
            ]
        );
    }

    #[test]
    fn a_missing_or_wrong_path_is_reported() {
        let snippet = r#"
#[shard]
async fn overview(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    Ok(view! { "…" })
}

#[procedure("/save-set")]
async fn save_set(cx: &Cx) -> Result<()> {
    let user = require_user(cx).await?;
    Ok(())
}"#;
        assert_eq!(
            problems(snippet),
            [
                "3: #[shard] `overview` has no explicit `/shards/…` path",
                "9: #[procedure] `save_set` has no explicit `/rpc/…` path",
            ]
        );
    }
}
