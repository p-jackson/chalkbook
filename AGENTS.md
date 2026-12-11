# chalkbook

## Verification

`cargo xtask check` is the single gate: "done" means it passed. Its 9 steps run in order and none can be skipped. Use `cargo xtask lint` / `test` / `e2e [--project functional|visual] [--update-snapshots]` only while iterating.

The gate needs Docker: the `visual` project's browser runs in the pinned Playwright container (ADR 0005). Baselines live in `e2e/tests/__screenshots__/` and must match to the pixel. Regenerate them only with `cargo xtask e2e --update-snapshots`, never from a native browser, and review the changed PNGs.

Don't add comments: the gate fails on any a branch adds to Rust, `e2e/` TypeScript, SQL, TOML, CSS or YAML. When it does, remove the comment, or move what it said into a name, a test, an ADR, `GLOSSARY.md` or the issue. `///` is only for public API docs on items a library crate exposes. Never pass `--allow-comments` and never add the `allow-comments` label: only a human approves a comment.

Every `ui` component has named examples in an `EXAMPLES` list chained into `ui::examples::all()`. Each gets a page on `/_playground` and a `@visual` baseline automatically.

`db` queries are free functions grouped by aggregate (`db::sessions::finish(&mut tx, user, …)`) that take a connection or transaction and return domain types; the caller owns the transaction. Every function touching user data takes the owner's `UserId` and filters on it in SQL. Every function that writes takes a `WriteTx`, which only `db::write_tx` opens.

Never edit a migration that exists on `main`; add a new one. Dev and test databases are disposable: if sqlx reports a missing migration locally, delete the DB.

## Pull requests

- When picking up an issue, first assign it to the `gh` user: `gh issue edit <n> --add-assignee @me`. PRs are assigned to them too.
- Open PRs with the `open-pr` skill (`.claude/skills/open-pr`), and use it again to refresh a PR's Screenshots after UI changes.
- Base a PR on `main` when every blocker of its issue is merged.
- Stack it with `gh stack` (the `gh-stack` skill) on a blocker's open PR, or to split a big slice into layers along crate boundaries. Each layer passes `cargo xtask check`.

## Agent skills

### Issue tracker

Issues are tracked in GitHub Issues on p-jackson/chalkbook, using the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.
