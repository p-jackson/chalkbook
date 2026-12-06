# Styling lives only in the `ui` crate, enforced by a test

All markup styling (Tailwind classes, inline styles, the theme) lives in the `ui` crate, and its components are presentational: everything arrives through props, and they never touch the database. Pages, layouts, shards and procedures in `web` load data and compose `ui` components. They may use plain HTML elements, signals and event handlers, but never a `class` or `style`. We chose this so agents can't scatter one-off styling across pages, and so the rule is checked by a machine, not by review.

Enforcement has three layers:

- **Crate boundaries:** `ui` doesn't depend on `db`, so a component can't query.
- **A `boundaries` test run by `cargo test`:** it parses the source with `syn` and fails with `file:line`, the rule and the fix. It catches:
  - `class`, `style`, `class!`, `<style>` or `<script>` in `web`, including inside `attributes!`;
  - raw palette colours or arbitrary `[…]` Tailwind values anywhere, since only theme tokens are allowed;
  - any `domain::` path in `ui` other than `domain::model`;
  - stray `.css`/`.js` files outside `ui`.
- **Tailwind's `@source` limited to `ui/src/**`:** a class that slips through anywhere else produces no CSS.

## Considered Options

- **Allow layout-only classes (`flex gap-4`) on pages:** rejected. Telling layout classes from other styling needs judgement, so it can't be checked mechanically. `ui` provides layout primitives (`stack`, `row`, `grid`, …) with enum props instead.
- **Component-scoped CSS via the third-party `topcoat-css` crate:** rejected as too young (v0.1, a handful of downloads).
- **Custom Clippy lints (dylint):** rejected as heavy for checks that are really about token streams inside macros.
- **`ui` with no `domain` dependency at all, mapping into `ui`-owned prop structs:** rejected in favour of letting `ui` use `domain::model` types. Computations stay out of reach because they are free functions in other `domain` modules, never methods on model types.

## Consequences

- Topcoat doesn't enforce any of this. The `boundaries` test has to keep pace with Topcoat's macro syntax when it changes.
- `domain::model` types may only carry constructors, accessors and display formatting. Anything computed (e1RM, Backoff suggestions, Last Time) is a free function, so `ui` can't call it.
- Components use only the theme tokens, so restyling the app means editing `:root` and `.dark` in `styles.css`. Shadows are turned off as `0 0 #0000`, not `none`, because Tailwind combines shadows and the focus ring in one `box-shadow`.
