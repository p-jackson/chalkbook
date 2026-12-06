# Client interactivity uses Topcoat's runtime, including shards and procedures

Browser behaviour (the set sheet's keypad, draft and RPE grid; re-rendering the Session overview after a save) is built with Topcoat's own runtime: signals, `$(…)` expressions, `@event`/`:bind` attributes, `#[shard]` and `#[procedure]`. We do this even though the runtime is labelled "highly experimental" and its API changes every few weeks. Staying on the framework's own path beats maintaining a parallel JS layer, and we accept the cost of keeping up with upgrades.

The split follows Topcoat UI's own pattern. `ui` components own presentational behaviour and take `Expr<T>`/`Signal<T>` props, with event handlers passed in through `attrs`. `web` owns app logic: the signals that hold app state (as `#[record]` types defined in `ui`), handler expressions, shards and procedures. Where the expression vocabulary falls short (no string parsing, no `match`, no `Vec` push), `raw!` fills the gap with a Rust equivalent. If `raw!` starts to dominate a component, that is escalated, not quietly worked around.

Shard and procedure endpoints skip page and layout guards and take untrusted input. So each one starts with the auth guard, declares an explicit stable path (`/rpc/…`, `/shards/…`) so open pages survive a deploy, and every `db` function scopes by the owner's user id. The `boundaries` test checks the first two.

## Considered Options

- **Plain-JS custom elements with no bundler, type-checked by `tsc --checkJs`:** rejected. They are stable and independent of Topcoat, but a second, hand-written client layer outside the framework.
- **htmx / Alpine:** rejected. A second templating dialect inside `view!` attributes.
- **Form POST → redirect only, with no shards or procedures:** kept as the default for most writes. It's rejected for Session logging, where a full reload after every set costs scroll position and flow on the phone.

## Exception: the wake script

The document shell in `ui::document` has one hand-written inline script. It fetches `/wake` on `document`'s `visibilitychange` and `window`'s `pageshow`, so a suspended Machine starts resuming before anything is tapped (ADR 0007). The runtime can only bind `@event` handlers to elements, so neither event can be handled its way. The script lives in `ui` because `web` may not contain `<script>` (ADR 0003). Every page's shell has the same script, so the runtime keeps it across client-side navigations. It's the only hand-written script in v1.
