//! [`Rule::NoWritesOnGet`]: no GET request changes state. That rule, with
//! `SameSite=Lax` cookies and Topcoat's `OriginPolicy`, is the CSRF defence
//! (Auth and sign-up, #14). It has two halves:
//!
//! - **`db`:** every function whose SQL writes (`INSERT`, `UPDATE`, `DELETE`,
//!   `REPLACE`) takes a `WriteTx`, and only `db::write_tx` opens one. So a write
//!   always goes through `write_tx`.
//! - **`web`:** no GET handler reaches `write_tx`. GET handlers are `#[page]`s
//!   serving GET (the default), `#[route]`s serving GET, HEAD or `*`, and
//!   `#[layout]`s, which wrap GET pages. "Reaches" follows calls through `web`'s
//!   own functions and components by name, including calls inside `view!`.
//!   Matching by name can only over-report, never miss a call.
//!
//! One write is allowed on GET: `extend_login`, which `require_user` calls to
//! push the requester's own Login forward at most once a day (Auth and sign-up,
//! #14). A forged request can only make a victim's Login last longer, which
//! gains an attacker nothing. Calls are not followed into it; anything else
//! reaching `write_tx` is still reported.

use std::collections::{BTreeSet, HashMap, VecDeque};

use proc_macro2::TokenTree;
use syn::visit::{self, Visit};

use crate::{
    Rule, SourceFile, Violation,
    scan::{is_parens, last_segment, sequences, string_literals},
};

const WRITE_TX: &str = "write_tx";

/// `web` functions a GET handler may reach although they write. See the module
/// docs for why each is safe.
const ALLOWED_ON_GET: [&str; 1] = ["extend_login"];

// ---------------------------------------------------------------------------
// web: GET handlers never reach write_tx

/// A function in `web`, and the names it calls.
struct WebFn<'a> {
    name: String,
    source: &'a SourceFile,
    line: usize,
    is_get_handler: bool,
    calls: BTreeSet<String>,
}

pub(crate) fn check_web(sources: &[&SourceFile]) -> Vec<Violation> {
    let mut fns = Vec::new();
    for source in sources {
        let mut collector = FnCollector {
            source,
            fns: Vec::new(),
        };
        collector.visit_file(&source.ast);
        fns.extend(collector.fns);
    }

    let mut by_name: HashMap<&str, Vec<&WebFn<'_>>> = HashMap::new();
    for function in &fns {
        by_name.entry(&function.name).or_default().push(function);
    }

    fns.iter()
        .filter(|function| function.is_get_handler)
        .filter_map(|handler| {
            let chain = path_to_write(handler, &by_name)?;
            Some(Violation {
                file: handler.source.path.clone(),
                line: handler.line,
                rule: Rule::NoWritesOnGet,
                problem: format!(
                    "GET handler `{}` can write to the database: {}",
                    handler.name,
                    chain.join(" → ")
                ),
                fix: "do the write in a POST handler (a form POST that redirects, or a \
                      #[procedure]) and keep GET handlers read-only",
            })
        })
        .collect()
}

/// The chain of calls from `handler` to `write_tx`, if there is one.
fn path_to_write(
    handler: &WebFn<'_>,
    by_name: &HashMap<&str, Vec<&WebFn<'_>>>,
) -> Option<Vec<String>> {
    let mut queue = VecDeque::from([vec![handler.name.clone()]]);
    let mut seen = BTreeSet::from([handler.name.clone()]);
    while let Some(chain) = queue.pop_front() {
        let current = chain.last()?;
        let callees = by_name.get(current.as_str()).into_iter().flatten();
        for callee_name in callees.flat_map(|function| &function.calls) {
            if ALLOWED_ON_GET.contains(&callee_name.as_str()) {
                continue;
            }
            let mut next = chain.clone();
            next.push(callee_name.clone());
            if callee_name == WRITE_TX {
                return Some(next);
            }
            if by_name.contains_key(callee_name.as_str()) && seen.insert(callee_name.clone()) {
                queue.push_back(next);
            }
        }
    }
    None
}

struct FnCollector<'a> {
    source: &'a SourceFile,
    fns: Vec<WebFn<'a>>,
}

impl<'ast> Visit<'ast> for FnCollector<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let mut calls = CallCollector::default();
        calls.visit_block(&item.block);
        self.fns.push(WebFn {
            name: item.sig.ident.to_string(),
            source: self.source,
            line: item.sig.ident.span().start().line,
            is_get_handler: item.attrs.iter().any(serves_get),
            calls: calls.names,
        });
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        let mut calls = CallCollector::default();
        calls.visit_block(&item.block);
        self.fns.push(WebFn {
            name: item.sig.ident.to_string(),
            source: self.source,
            line: item.sig.ident.span().start().line,
            is_get_handler: false,
            calls: calls.names,
        });
        visit::visit_impl_item_fn(self, item);
    }
}

/// Whether a handler attribute makes its function answer GET requests.
fn serves_get(attr: &syn::Attribute) -> bool {
    let kind = last_segment(attr.path());
    let methods = declared_methods(attr);
    match kind.as_deref() {
        Some("layout") => true,
        // A page serves GET unless it names other methods; a route always names
        // its methods, so one that doesn't parse is treated as GET to be safe.
        Some("page" | "route") => methods.is_none_or(|methods| {
            methods
                .iter()
                .any(|method| matches!(method.as_str(), "GET" | "HEAD" | "*"))
        }),
        _ => false,
    }
}

/// The methods named at the start of a handler attribute: `GET`, `[GET, POST]`
/// or `*`. `None` when it names none.
fn declared_methods(attr: &syn::Attribute) -> Option<Vec<String>> {
    let syn::Meta::List(list) = &attr.meta else {
        return None;
    };
    let first = list.tokens.clone().into_iter().next()?;
    if let TokenTree::Ident(ident) = &first
        && ident.to_string().chars().all(|c| c.is_ascii_uppercase())
    {
        return Some(vec![ident.to_string()]);
    }
    if let TokenTree::Group(group) = &first
        && group.delimiter() == proc_macro2::Delimiter::Bracket
    {
        let idents = group.stream().into_iter().filter_map(|tree| {
            let TokenTree::Ident(ident) = tree else {
                return None;
            };
            Some(ident.to_string())
        });
        return Some(idents.collect());
    }
    if let TokenTree::Punct(punct) = &first
        && punct.as_char() == '*'
    {
        return Some(vec!["*".to_owned()]);
    }
    None
}

/// The names a function body calls or refers to: functions, methods, paths
/// used as values, and `name(…)` inside macros (component calls in `view!`).
#[derive(Default)]
struct CallCollector {
    names: BTreeSet<String>,
}

impl<'ast> Visit<'ast> for CallCollector {
    fn visit_expr_path(&mut self, expr: &'ast syn::ExprPath) {
        if let Some(name) = last_segment(&expr.path) {
            self.names.insert(name);
        }
        visit::visit_expr_path(self, expr);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.names.insert(call.method.to_string());
        visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        sequences(&mac.tokens, &mut |trees| {
            for (index, tree) in trees.iter().enumerate() {
                if let TokenTree::Ident(ident) = tree
                    && (is_parens(trees.get(index + 1)) || ident == WRITE_TX)
                {
                    self.names.insert(ident.to_string());
                }
            }
        });
        visit::visit_macro(self, mac);
    }
}

// ---------------------------------------------------------------------------
// db: every function that writes takes a WriteTx

const QUERY_MACROS: [&str; 6] = [
    "query",
    "query_as",
    "query_scalar",
    "query_unchecked",
    "query_as_unchecked",
    "query_scalar_unchecked",
];

pub(crate) fn check_db(source: &SourceFile) -> Vec<Violation> {
    let mut visitor = DbVisitor {
        source,
        found: Vec::new(),
    };
    visitor.visit_file(&source.ast);
    visitor.found
}

struct DbVisitor<'a> {
    source: &'a SourceFile,
    found: Vec<Violation>,
}

impl DbVisitor<'_> {
    fn check_fn(&mut self, sig: &syn::Signature, block: &syn::Block) {
        let mut writes = WriteFinder::default();
        writes.visit_block(block);
        let Some(line) = writes.first_write else {
            return;
        };
        let takes_write_tx = sig.inputs.iter().any(|input| match input {
            syn::FnArg::Typed(typed) => {
                let mut finder = WriteTxFinder(false);
                finder.visit_type(&typed.ty);
                finder.0
            }
            syn::FnArg::Receiver(_) => false,
        });
        if !takes_write_tx {
            self.found.push(Violation {
                file: self.source.path.clone(),
                line,
                rule: Rule::NoWritesOnGet,
                problem: format!("`{}` writes but doesn't take a `WriteTx`", sig.ident),
                fix: "take `tx: &mut WriteTx` and run the query on `tx.conn()`; callers open \
                      it with db::write_tx, which GET handlers can't reach",
            });
        }
    }
}

impl<'ast> Visit<'ast> for DbVisitor<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.check_fn(&item.sig, &item.block);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.check_fn(&item.sig, &item.block);
        visit::visit_impl_item_fn(self, item);
    }
}

/// The line of the first query macro whose SQL writes.
#[derive(Default)]
struct WriteFinder {
    first_write: Option<usize>,
}

impl<'ast> Visit<'ast> for WriteFinder {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let is_query =
            last_segment(&mac.path).is_some_and(|name| QUERY_MACROS.contains(&name.as_str()));
        if is_query
            && self.first_write.is_none()
            && let Some((sql, line)) = string_literals(&mac.tokens).into_iter().next()
            && is_write_sql(&sql)
        {
            self.first_write = Some(line);
        }
        visit::visit_macro(self, mac);
    }
}

struct WriteTxFinder(bool);

impl<'ast> Visit<'ast> for WriteTxFinder {
    fn visit_path_segment(&mut self, segment: &'ast syn::PathSegment) {
        if segment.ident == "WriteTx" {
            self.0 = true;
        }
        visit::visit_path_segment(self, segment);
    }
}

/// Whether `sql` changes data: an `INSERT`, `UPDATE`, `DELETE` or `REPLACE`,
/// possibly after a `WITH` clause.
fn is_write_sql(sql: &str) -> bool {
    let words: Vec<String> = sql
        .lines()
        .map(|line| line.split("--").next().unwrap_or_default())
        .flat_map(|line| line.split(|c: char| !c.is_ascii_alphabetic()))
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_uppercase)
        .collect();
    let is_write =
        |word: &String| matches!(word.as_str(), "INSERT" | "UPDATE" | "DELETE" | "REPLACE");
    match words.first().map(String::as_str) {
        Some("WITH") => words.iter().any(is_write),
        Some(_) => words.first().is_some_and(is_write),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::is_write_sql;
    use crate::{Rule, check_sources, parse};

    fn problems(files: &[(&str, &str)]) -> Vec<String> {
        let sources: Vec<_> = files
            .iter()
            .map(|(path, text)| parse(Path::new(path), text).unwrap())
            .collect();
        check_sources(&sources)
            .into_iter()
            .filter(|violation| violation.rule == Rule::NoWritesOnGet)
            .map(|violation| {
                format!(
                    "{}:{}: {}",
                    violation.file.display(),
                    violation.line,
                    violation.problem
                )
            })
            .collect()
    }

    #[test]
    fn a_get_page_or_route_that_writes_is_reported() {
        let app = r#"
#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let mut tx = db::write_tx(pool(cx)).await?;
    Ok(view! {})
}

#[route(GET)]
async fn bump(cx: &Cx) -> Result<&'static str> {
    let tx = write_tx(pool(cx)).await?;
    Ok("ok")
}"#;
        assert_eq!(
            problems(&[("crates/web/src/app.rs", app)]),
            [
                "crates/web/src/app.rs:3: GET handler `home` can write to the database: home → write_tx",
                "crates/web/src/app.rs:9: GET handler `bump` can write to the database: bump → write_tx",
            ]
        );
    }

    #[test]
    fn writes_through_helpers_layouts_and_components_are_reported() {
        let app = r#"
#[layout]
async fn root(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
    touch_last_seen(cx).await?;
    Ok(view! { (slot) })
}

#[page("/history")]
async fn history(cx: &Cx) -> Result<impl View> {
    Ok(view! { <main> session_list(user: 1) </main> })
}"#;
        let helpers = r"
async fn touch_last_seen(cx: &Cx) -> Result<()> {
    let tx = db::write_tx(pool(cx)).await?;
    Ok(())
}

#[component]
async fn session_list(cx: &Cx, user: i64) -> Result<impl View> {
    touch_last_seen(cx).await?;
    Ok(view! {})
}";
        assert_eq!(
            problems(&[
                ("crates/web/src/app.rs", app),
                ("crates/web/src/helpers.rs", helpers),
            ]),
            [
                "crates/web/src/app.rs:3: GET handler `root` can write to the database: root → touch_last_seen → write_tx",
                "crates/web/src/app.rs:9: GET handler `history` can write to the database: history → session_list → touch_last_seen → write_tx",
            ]
        );
    }

    #[test]
    fn post_handlers_and_read_only_gets_are_fine() {
        let app = r#"
#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let sessions = db::sessions::list(pool(cx), user).await?;
    Ok(view! { <form method="post" action=(href!(start))></form> })
}

#[page(POST)]
async fn start(cx: &Cx) -> Result<impl View> {
    let mut tx = db::write_tx(pool(cx)).await?;
    Ok(view! {})
}

#[route([POST, PUT])]
async fn save(cx: &Cx) -> Result<()> {
    let mut tx = db::write_tx(pool(cx)).await?;
    Ok(())
}

#[procedure("/rpc/save-set")]
async fn save_set(cx: &Cx) -> Result<()> {
    let user = require_user(cx).await?;
    let mut tx = db::write_tx(pool(cx)).await?;
    Ok(())
}"#;
        assert_eq!(
            problems(&[("crates/web/src/app.rs", app)]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn extending_the_requesters_login_is_allowed_on_get() {
        let app = r"
#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    Ok(view! {})
}";
        let auth = r"
pub(crate) async fn require_user(cx: &Cx) -> Result<UserId, AuthError> {
    current_user(cx).await
}

async fn current_user(cx: &Cx) -> Result<Option<UserId>> {
    extend_login(cx).await?;
    Ok(None)
}

async fn extend_login(cx: &Cx) -> Result<()> {
    let mut tx = db::write_tx(pool(cx)).await?;
    Ok(())
}";
        assert_eq!(
            problems(&[
                ("crates/web/src/app.rs", app),
                ("crates/web/src/auth.rs", auth),
            ]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn other_writes_beside_the_allowed_one_are_still_reported() {
        let app = r"
#[page]
async fn home(cx: &Cx) -> Result<impl View> {
    let user = require_user(cx).await?;
    Ok(view! {})
}";
        let auth = r"
pub(crate) async fn require_user(cx: &Cx) -> Result<UserId, AuthError> {
    extend_login(cx).await?;
    touch_last_seen(cx).await
}

async fn extend_login(cx: &Cx) -> Result<()> {
    db::write_tx(pool(cx)).await?;
    Ok(())
}

async fn touch_last_seen(cx: &Cx) -> Result<()> {
    db::write_tx(pool(cx)).await?;
    Ok(())
}";
        assert_eq!(
            problems(&[
                ("crates/web/src/app.rs", app),
                ("crates/web/src/auth.rs", auth),
            ]),
            [
                "crates/web/src/app.rs:3: GET handler `home` can write to the database: home → require_user → touch_last_seen → write_tx"
            ]
        );
    }

    #[test]
    fn star_and_head_routes_count_as_get() {
        let app = r"
#[route(*)]
async fn hook(cx: &Cx) -> Result<()> { db::write_tx(pool(cx)).await?; Ok(()) }

#[route([HEAD, POST])]
async fn probe(cx: &Cx) -> Result<()> { db::write_tx(pool(cx)).await?; Ok(()) }";
        assert_eq!(problems(&[("crates/web/src/app.rs", app)]).len(), 2);
    }

    #[test]
    fn db_functions_that_write_must_take_a_write_tx() {
        let sessions = r#"
pub async fn finish(tx: &mut WriteTx, user: UserId, id: SessionId) -> Result<(), Error> {
    sqlx::query!("UPDATE sessions SET ended_local = ? WHERE id = ? AND user_id = ?", a, b, c)
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn delete_all(pool: &Pool, user: UserId) -> Result<(), Error> {
    sqlx::query!(
        "
        -- Gone for good.
        DELETE FROM sessions WHERE user_id = ?",
        user
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list(pool: &Pool, user: UserId) -> Result<Vec<Session>, Error> {
    sqlx::query_as!(Session, "SELECT * FROM sessions WHERE user_id = ?", user)
        .fetch_all(pool)
        .await
}"#;
        assert_eq!(
            problems(&[("crates/db/src/sessions.rs", sessions)]),
            ["crates/db/src/sessions.rs:11: `delete_all` writes but doesn't take a `WriteTx`"]
        );
    }

    #[test]
    fn write_sql_is_recognized() {
        assert!(is_write_sql("INSERT INTO sets (reps) VALUES (?)"));
        assert!(is_write_sql("  update sets SET reps = 1"));
        assert!(is_write_sql("-- comment\nDELETE FROM sets"));
        assert!(is_write_sql("REPLACE INTO sets VALUES (1)"));
        assert!(is_write_sql(
            "WITH old AS (SELECT id FROM sets) DELETE FROM sets WHERE id IN old"
        ));
        assert!(!is_write_sql("SELECT updated_at FROM sets"));
        assert!(!is_write_sql("WITH x AS (SELECT 1) SELECT * FROM x"));
        assert!(!is_write_sql(""));
    }
}
