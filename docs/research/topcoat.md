# Research: what Topcoat offers

Issue: #2. Researched 2026-12-05 against `tokio-rs/topcoat` at commit
[`f749336e`](https://github.com/tokio-rs/topcoat/tree/f749336e2e65c4478252ccc5d865486653cdd7ff)
(2026-12-01) and the latest release, **0.12.1** (2026-11-10).

Source shorthand used below. `[repo:<path>]` means
`https://github.com/tokio-rs/topcoat/blob/f749336e2e65c4478252ccc5d865486653cdd7ff/<path>`.
Most `docs/*.md` files in the repo are also the rustdoc module pages on
[docs.rs/topcoat](https://docs.rs/topcoat/latest/topcoat/).

## TL;DR

- **It is unambiguous.** Topcoat is the Tokio project's full-stack, server-rendered Rust web
  framework, announced 2026-07-22 by Carl Lerche and Julien Scholz
  ([Tokio blog](https://tokio.rs/blog/2026-07-22-announcing-topcoat)). The only other "Topcoat"
  is an unrelated Adobe CSS library from about 2013 ([topcoat.io](https://topcoat.io/),
  [github.com/topcoat/topcoat](https://github.com/topcoat/topcoat)), last released at 0.8.0.
- **Rendering:** everything is rendered on the server by async `#[component]` functions using a
  `view!` macro. Interactivity comes from an optional JS runtime: `$(...)` Rust expressions are
  compiled to JavaScript, `#[shard]` components re-render on the server and are swapped in, and
  `#[procedure]` server functions can be called from the browser. There is no WASM. htmx,
  Alpine AJAX and Datastar integrations are also offered.
- **Component library: yes.** "Topcoat UI" is shadcn/ui-style. The `topcoat ui` CLI copies
  34 components into `src/components/`, where you own and edit them. They are styled **only with
  Tailwind utility classes**, which read CSS variables from one theme file, `styles.css`.
  Topcoat has no scoped-CSS feature.
- **Auth:** session *tokens* are built in (`__Host-` cookie, hashed token, start/stop/refresh/
  rotate). You store the session records and users in your own database. The router has default
  cross-origin (CSRF) protection. There is no built-in authentication (login, password hashing,
  users); that is on the roadmap.
- **Forms:** a serde `Form<T>` extractor (400 on malformed input) and multipart. There is no
  validation framework; that is also on the roadmap.
- **Testing:** there is no dedicated test harness or guide. You can drive the router in-process
  with `Router::handle(http::Request) -> Response`, and render a view to an HTML string with
  `Cx::new()` and `view.single().await?.html`.
- **Maturity:** about 8 months old. The README says "Early-stage and experimental. Expect breaking
  changes." Releases are 0.x roughly every 2–3 weeks, and most bump the minor version, which is
  how 0.x signals breaking changes. Activity is high (7.4k stars), but one author wrote about 90%
  of the commits.

## 1. What it is, and who maintains it

- Description: "a modular, batteries-included Rust framework for building full-stack apps. It
  prioritizes simplicity and productivity." [repo:README.md]
- Warning: "**Early-stage and experimental. Expect breaking changes.**" [repo:README.md]
- Hosted in the `tokio-rs` GitHub org and MIT-licensed. The repo was created 2026-04-03 and had
  7,418 stars, 317 forks and 70 open issues/PRs as of 2026-12-05 (GitHub API
  `repos/tokio-rs/topcoat`).
- Announced 2026-07-22. The post calls it "just the first release of Topcoat" and says "The
  client-side reactivity system is still in the early stages of development and has some
  limitations." It positions Topcoat against Leptos/Dioxus by not using WebAssembly, and says
  "Topcoat and Axum cover very different use cases"
  ([Tokio blog](https://tokio.rs/blog/2026-07-22-announcing-topcoat)).
- Release cadence, from git tags: v0.4.0 2026-07-27, v0.6.0 08-17, v0.7.0 09-05, v0.8.0 09-09,
  v0.9.0 09-24, v0.10.0 10-03, v0.11.0 10-24, v0.12.0 11-09, v0.12.1 11-10. The changelogs
  mark breaking changes in minor releases. For example, 0.12.0 requires a leading `cx: &Cx` on
  every component [repo:crates/topcoat-ui/CHANGELOG.md].
- Bus factor: of 1,073 commits, Julien Scholz wrote 973, akoll 19 and Carl Lerche 12
  (`git shortlog -sn` at the pinned commit). There were 27 commits to `main` between 2026-11-05
  and 2026-12-05 (GitHub API).
- Downloads: `topcoat` has about 159k all-time on crates.io (crates.io API, 2026-12-05).
- MSRV: the workspace declares `rust-version = "1.99"` [repo:Cargo.toml]. Built on hyper 1 and
  tokio [repo:Cargo.toml].
- It ships agent-oriented docs: `llms.txt` and `AGENTS.md` in the repo root. The README tells
  agents to read `llms.txt` [repo:README.md], [repo:llms.txt].

## 2. Rendering model

- **Server-rendered HTML.** "Topcoat renders all markup on the server: components can be async
  and query the database directly, eliminating … a separate API layer." [repo:README.md]
- `view!` mixes HTML with Rust control flow (`for`, `if`, `match`) and component calls with
  named arguments. `#[component]` turns an `async fn(cx: &Cx, …) -> Result<impl View>` into
  something you can call from markup. Output is escaped by position, and the only opt-out is
  `write_str_unescaped` [repo:docs/view/view.md], [repo:docs/view/component.md].
- `topcoat fmt` formats the bodies of `view!` and other macros [repo:docs/cli/fmt.md].
- Streaming and partial content: `suspense` (shows a fallback while content loads),
  `error_boundary`, and `live!`/`emit!` (replace part of a page as async work produces HTML)
  [repo:README.md], [repo:docs/view/live.md].
- **Client interactivity (optional, "highly experimental")** [repo:docs/runtime.md]:
  - `signal(cx, || init)` holds browser state. A `$(...)` expression is a subset of Rust that
    the server evaluates for the first render and that is also compiled to JS, so it re-runs in
    the browser. `@event=` attributes attach handlers and `:attr=` attributes bind values.
    Include it with `topcoat::runtime::script()` and `RuntimeLayer`.
  - `#[shard]` is a component that re-renders on the server when its arguments change, and the
    new HTML is swapped in place. Each shard has its own HTTP endpoint, and "Its page and layout
    guards do not run for requests to that endpoint", so **authorize inside the shard**
    [repo:docs/runtime.md], [repo:docs/runtime/shard.md].
  - `#[procedure]` is an async server function called from a runtime expression, with its own
    endpoint. Validate its arguments and authorize inside it [repo:docs/runtime/procedure.md].
  - `link` provides client-side navigation with prefetching [repo:README.md].
- Other interaction libraries are supported as features: `htmx`, `alpine-ajax`, `datastar`. You
  pick one with `topcoat new --interaction topcoat|htmx|datastar|alpine-ajax|none`
  [repo:docs/cli/new.md], [repo:docs/htmx.md].
- Also available: WebSockets, SSE and multipart, each behind a feature
  [repo:docs/router/content.md].

## 3. Routing

- Handlers are `#[page]` (returns a `View`; GET by default, other methods via
  `#[page(POST)]`), `#[route(METHOD)]` (returns any `IntoResponse`) and `#[layout]` (wraps
  child pages through a `Slot`) [repo:docs/router/page.md], [repo:docs/router/route.md],
  [repo:docs/router/layout.md].
- **Module-based routing** (optional, no build step): `module_router!()` builds the route tree
  from `src/app.rs` and `src/app/**`. `app.rs` maps to `/` plus the root layout, `about.rs` to
  `/about`, `_group.rs` is a layout with no URL segment, and `posts/id.rs` maps to
  `/posts/{post_id}` [repo:README.md], [repo:docs/router/module.md]. You can also register
  routes explicitly or have them auto-discovered (`--routing module|discover|manual`)
  [repo:docs/cli/new.md].
- `href!(crate::app::home)` builds type-checked links, form actions and redirects
  [repo:docs/router/href.md].
- Middleware: Topcoat `#[layer]`s, plus tower interop (`TowerRoute`, `TowerLayer`,
  `TowerService`). The tower interop can mount an existing axum app under a path
  [repo:docs/router/layer.md], [repo:docs/router/tower.md].
- The project prefers "functions, not middlewares" for request logic, such as
  `current_user(cx)`, with `#[memoize]` caching results per request [repo:docs/context.md].
- Shared state such as a DB pool goes into the typed context with `RouterBuilder::with(value)`
  and is read with `context::<T>(cx)` [repo:docs/context.md].
- Serving: `topcoat::start(router)` binds to `HOST`/`PORT`, defaulting to `127.0.0.1:3000`
  [repo:crates/topcoat/src/serve.rs]. **On fly.io set `HOST=0.0.0.0`** or the app will not be
  reachable (an inference from the default).

## 4. Forms and validation

- A handler takes `cx: &Cx` plus at most one body extractor, such as `Form(input): Form<T>` for
  serde URL-encoded data or `Json<T>`. Built-in extractors reject malformed input with **400**.
  The default body limit is 2 MiB (`BodyLimit`), and `Multipart` is behind a feature
  [repo:docs/router/content.md], [repo:docs/router/page.md].
- A `#[page(POST)]` can answer a form post by re-rendering a view, and a page can also be called
  as a component with a `body:` prop [repo:docs/router/page.md].
- Redirects: `see_other(href!(...).resolve(cx))`, and `.ok_or_redirect(...)` for guards
  [repo:docs/session.md].
- **No validation framework.** "Validations" is an unchecked roadmap item, as is "Better Toasty
  integration (safely create/update records from forms …)" [repo:README.md]. The Alpine AJAX
  guide shows the manual pattern: return **422** with the re-rendered form and an error
  [repo:docs/alpine_ajax.md].
- Topcoat UI ships `field`, `field_label`, `field_description`, `field_group`, `input`,
  `textarea`, `select`, `checkbox`, `radio_group` and `switch` components for form layout
  [repo:crates/topcoat-ui/registry/registry.toml], [repo:docs/ui.md].

## 5. Sessions, cookies, auth, CSRF

- **Cookies:** `CookieLayer` plus `cookies(cx)`, built on the `cookie` crate, with signed,
  encrypted and prefixed (`__Host-`, `__Secure-`) cookies. Writes must happen before the
  response body starts streaming [repo:docs/cookie.md].
- **Sessions are on by default and bring-your-own-storage** [repo:docs/session.md]:
  - The token is 32 random bytes in a cookie with `__Host-`, `Secure`, `HttpOnly`,
    `SameSite=Lax` and `Path=/`. You store only its SHA-256 `TokenHash`, the user ID and the
    expiry, in a database you choose.
  - `session::start` (login; always issues a new token, which prevents fixation), `token_hash`
    (look up the current request's session), `stop` (logout), `refresh` (sliding expiration)
    and `rotate` (after a privilege change). The default lifetime is 30 days and can be changed
    with `SessionLifetime`.
  - The recommended pattern is a `current_user(cx)` helper memoized per request and called from
    the pages and components that need it. A pluggable `TokenStore` can read the token from an
    `Authorization: Bearer` header instead of a cookie.
- **CSRF:** the router's default `OriginPolicy` "rejects state-changing browser requests and
  WebSocket handshakes from untrusted origins" with a 403, based on Origin and fetch-metadata
  headers. Requests with neither header pass. It does not protect a state-changing `GET`
  [repo:crates/topcoat-router/src/origin.rs], [repo:docs/session.md].
- **Not provided:** user accounts, password hashing, OAuth or passkeys. "Authentication" is an
  unchecked roadmap item [repo:README.md]. You would add something like `argon2` yourself.
- **Database:** there is no sqlx integration. The first-party ORM is Toasty, and
  `topcoat new --recommended` uses Toasty with SQLite [repo:docs/cli/new.md],
  [repo:examples/toasty-todo]. Topcoat does not require a database, so a `sqlx::SqlitePool`
  placed in context with `.with(pool)` should work like any other context value. That is an
  inference: no first-party sqlx example exists (a grep of the repo for `sqlx` found nothing).

## 6. Testing handlers and views

There is **no testing guide, test-client crate or snapshot helper** in the docs (a grep of `docs/`
for testing material finds only the mail and context notes below). What the APIs support:

- **Whole-app / handler tests:** `Router::handle(&self, request: http::Request) -> Response` "Dispatches a
  request to the route registered for its path and method". Unmatched paths return 404 and wrong
  methods 405, and a panic becomes a 500. `handle_with(request, values)` injects context values,
  such as a test DB pool or a fake clock, that shadow the builder's values
  [repo:crates/topcoat-router/src/router.rs]. Topcoat's own crate tests use this pattern, for
  example `block_on(router.handle(request...))` [repo:crates/topcoat-router/src/compression.rs].
  `TowerService` also exposes the router as a tower `Service` [repo:docs/router/tower.md].
- **Component / view tests:** build a context with `Cx::new().with(value)` ("For tests, start
  with an empty `Cx::new()` and add the values the test needs" [repo:docs/context.md]), then
  `view.single().await?.html` returns the HTML string [repo:examples/routerless/src/main.rs],
  [repo:crates/topcoat-view/src/rendered.rs].
- **Mail:** `MemoryTransport` collects sent mail in tests [repo:docs/mail.md].
- **UI drift:** the demo and example apps have a `registry_sync.rs` test that checks installed
  components against the registry via `topcoat_ui::Registry`
  [repo:demos/admin/tests/registry_sync.rs].
- Client runtime behaviour (`$(...)` compiled to JS) is tested inside Topcoat by Rust/JS
  "coherence" tests [repo:docs/runtime/coherence.md]. An app has no equivalent, so testing
  browser behaviour needs a real browser (for example Playwright).

## 7. Component library: Topcoat UI

**It exists, is first-party, and is explicitly shadcn-like.** "Topcoat UI is a component library
based on Tailwind inspired by shadcn/ui. Components are copied into your project via the
`topcoat ui` CLI command" [repo:README.md]. The UI crate was added on 2026-06-22 (git history of
`crates/topcoat-ui`) and has grown with each release, for example form fields and sidebar in 0.9
and popover and navigation menu in 0.11 [repo:crates/topcoat-ui/CHANGELOG.md]. The project calls
it early itself: "More Topcoat UI components, full 'blocks' e.g. sign-in form" is still on the
roadmap [repo:README.md].

**Distribution: copied in, with update tracking** [repo:docs/ui.md]:

- `topcoat ui init` writes `components.toml` (tracks installs) and `styles.css` (the theme).
  Both are meant to be committed.
- `topcoat ui add button` copies the source to `src/components/button.rs`, adds
  `mod button;` to `src/components.rs`, and installs any components it depends on. `--all`
  installs everything and `--components-dir` changes the directory.
- `topcoat ui update` **3-way merges** registry changes into files you have edited, leaving
  conflict markers if needed, and refuses to run on a dirty git tree. `topcoat ui remove`
  and `topcoat ui list` also exist.
- **Custom registries** are ordinary Cargo crates with a `registry.toml`, so you can depend on
  a crate and still copy its sources in. Third-party registries already exist, for example
  `topcoat-graph`, `topcoat-prompt` and `topcoat-ant-design` (crates.io search, 2026-12-05).
- Built-in components (34): accordion, alert, alert_dialog, avatar, badge, breadcrumb, button,
  card, checkbox, dialog, dropdown_menu, field, floating, hover_card, input, kbd, label,
  navigation_menu, pagination, popover, progress, radio_group, select, separator, sheet,
  sidebar, skeleton, spinner, switch, table, tabs, textarea, toggle, tooltip. There is one
  theme, `neutral` [repo:crates/topcoat-ui/registry/registry.toml],
  [repo:crates/topcoat-ui/registry/themes].
- Requires the `tailwind` feature and Iconify icons [repo:docs/cli/new.md].

**Styling: Tailwind utility classes inline in the component's Rust source, plus one global
theme file** [repo:docs/ui.md], [repo:crates/topcoat-ui/registry/src/components/button.rs]:

- Components put class strings in `view!` markup and in `class!(...)` helpers. Variants and
  sizes are enums whose `classes()` method returns Tailwind strings, for example
  `ButtonVariant::Primary => class!("bg-primary text-primary-foreground …")`. That is
  shadcn's `cva` pattern written as Rust enums.
- Theme values are CSS variables in `styles.css` (`--background`, `--card`, `--primary`, …,
  with a `.dark` block). Classes such as `bg-primary` read them. `styles.css` is also the
  Tailwind input, so it imports Tailwind and tells it to scan Rust source.
- Callers add classes through `attrs: attributes! { class="…" }`. These are **appended without
  resolving Tailwind conflicts** (there is no `tailwind-merge`), so to change a default reliably
  you edit the component [repo:docs/ui.md].
- Reusing a style happens through exported class helpers, for example `button_variants(...)` to
  make an `<a>` look like a button [repo:docs/ui.md].
- Components contain no `<style>` blocks (a grep of the registry finds none), and `topcoat-view`
  has **no scoped-style or CSS-modules feature**.

**Tailwind integration:** the `tailwind` feature runs the standalone Tailwind CLI (default 4.3.2, which
Topcoat downloads and verifies by checksum, so Node is not needed) from `build.rs`. It writes
the CSS as a content-hashed asset, which you link with `tailwind::stylesheet!()`. Tailwind
scans **every file under the package root** for literal class names by default. You can narrow
this with `@source "./src/**/*.rs"` or `.cwd("src")`. Classes built at runtime are not detected
[repo:docs/tailwind.md].

**Third-party scoped CSS:** `topcoat-css` (not from the Tokio project) adds a `css!{}` macro.
You write CSS inside a component and get hashed class names as checked Rust fields
(`style.card`; a typo is a compile error). A build script collects everything into one
stylesheet. It is very young: v0.1.6, about 117 downloads, created 2026-09-11
([crates.io/crates/topcoat-css](https://crates.io/crates/topcoat-css),
[github.com/FluxKraken/topcoat-css](https://github.com/FluxKraken/topcoat-css)).

## 8. Implications for our decisions

These are observations, not decisions.

- **Crate conventions.** Topcoat's own scaffold implies this layout: `src/app.rs` + `src/app/**`
  (routes, through module routing), `src/components.rs` + `src/components/**` (Topcoat UI's
  install target), `styles.css` and `components.toml` at the package root, and `build.rs` for
  Tailwind. `topcoat new --recommended` produces this layout, with Toasty+SQLite
  [repo:docs/cli/new.md], [repo:docs/ui.md]. Expect breaking upgrades every few weeks, so pin
  `topcoat` exactly.
- **Styling only at component level, enforced mechanically.** Topcoat does not enforce this.
  Tailwind classes work in any `view!`, including pages and layouts. Things that would make
  enforcement feasible:
  - Restrict Tailwind's `@source` to `src/components/**/*.rs`. Classes used elsewhere would
    then produce no CSS, so the rule enforces itself at runtime but fails silently.
  - Add a test or lint that rejects `class=` / `class!` outside `src/components/`. Topcoat UI's
    `attrs: attributes!{ class=… }` pass-through would also need banning or allow-listing.
  - Or use component-scoped CSS via third-party `topcoat-css`, which brings the immaturity risk
    described above.
  - Theme tokens live in one global `styles.css`. That is a deliberate global, which the rule
    would need to allow.
- **Auth.** Use Topcoat sessions for tokens and cookies, write our own `sessions`/`users`
  tables (sqlx or Toasty) and a password hash, and add a memoized `current_user(cx)` guard. Guard
  every shard and procedure individually, because layout guards do not cover their endpoints.
  The `__Host-`/`Secure` cookie needs HTTPS. fly.io provides it, and browsers generally treat
  `http://localhost` as a secure context, though that should be verified on iPhone Safari.
- **Testing.** Write in-process `Router::handle` tests against an in-memory or temporary SQLite
  database injected with `handle_with`, and render components to HTML strings with `Cx::new()`
  for unit tests. Use a real browser only if we adopt the experimental `$(...)` runtime. There
  is no first-party HTML assertion helper, so we would add one (for example `scraper`).
- **Interactivity on iPhone.** Plain forms with POST-redirect-GET work without the runtime.
  `#[shard]`, signals, htmx and others are opt-in, and the native runtime is labelled highly
  experimental.

## Open questions not settled by the sources

- Whether Toasty or sqlx is the better fit. Topcoat favours Toasty but does not require it, and
  this research did not evaluate Toasty.
- How `__Host-` cookies behave when developing locally on iPhone Safari over a LAN IP, which is
  plain HTTP and not localhost.
- There is no official deployment guide yet. "Docs for how to deploy Topcoat" is on the roadmap
  [repo:README.md].
