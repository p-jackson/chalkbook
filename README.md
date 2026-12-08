# Chalkbook

A gym training log for the iPhone. It records each Session: the Exercises, the sets with their Load, reps and RPE, and the four set types (Straight, Backoff, Myo-rep, To Failure). It also shows your history while you train (Last Time and Best), so you can decide what to aim for today. Chalkbook doesn't coach: it shows history and does arithmetic, but never suggests progression.

It's a server-rendered Rust app built on [Topcoat](https://github.com/tokio-rs/topcoat), with SQLite through sqlx, deployed to fly.io. It's for personal and friends-sized use, sign-up is by invite, and Loads are in kg only.

> **Status:** the skeleton. The workspace, the verification gate and CI are in place. The features are being built in the slices tracked under [Chalkbook v1](https://github.com/p-jackson/chalkbook/issues/23).

## Getting started

You need:

- [rustup](https://rustup.rs). `rust-toolchain.toml` pins the toolchain, and rustup installs it on first use.
- Node 24 or later, for the Playwright tests in `e2e/`.
- Docker, running. The visual tests' browser runs in the pinned `mcr.microsoft.com/playwright` image, pulled on first use.
- Two cargo tools:

  ```sh
  cargo install --locked cargo-deny@0.22.3
  cargo install --locked sqlx-cli@0.9.1 --no-default-features --features sqlite
  ```

Then run the gate:

```sh
cargo xtask check
```

On first run it installs the npm packages and Playwright's WebKit. If a cargo tool is missing, it stops and prints the command to install it.

## The gate

`cargo xtask check` is the single verification command: work is done when it passes. Its steps run in this order, the first failure stops the run, and none can be skipped:

1. `cargo fmt --check`
2. new comments: the branch adds none (see below)
3. clippy, with warnings as errors
4. `cargo deny check` (advisories, bans, licences, sources)
5. the production build (`web` without `test-support`)
6. migrations: none merged into `main` has changed, and `.sqlx/` matches the queries
7. the Rust tests: domain, db, web in-process, and the `boundaries` rules
8. `tsc` and eslint in `e2e/`
9. Playwright: `functional` in native WebKit, and `visual` (the `@visual` screenshot baselines) with its browser in the pinned Playwright container. CI passes `--functional-in-container`, which runs both in the container

It checks that Docker is running before step 1. For quicker loops while you work, use `cargo xtask lint`, `cargo xtask test` and `cargo xtask e2e [--project functional|visual]`. Only `--project functional` works without Docker.

`cargo deny` allows GPLv3-compatible licences, since Chalkbook is GPL-2.0-or-later, so Apache-2.0 is in and GPLv2-only is out. `webpki-roots` (CDLA-Permissive-2.0) is the one exception, for Topcoat's build-time downloader. Every RustSec advisory fails the gate: ignore one in `deny.toml` only with a reason and an issue to revisit it. Topcoat makes breaking changes in minor releases, so `topcoat` and `topcoat-asset` are pinned exactly.

## No comments

Names, types, tests, ADRs, `GLOSSARY.md` and issues carry the explanations, so step 2 fails when the branch adds a comment to Rust, `e2e/` TypeScript, SQL, TOML, CSS or YAML. The one exception is `///` (or `/** */`) on an item a library crate exposes publicly: a `pub` item reachable from its `src/lib.rs` through `pub` modules or `pub use`, and its `pub` fields and variants. Write those as public API docs.

It only looks at lines added since the merge-base with `main`, or with the PR's base branch in CI, so a comment that was approved once stays approved. To approve one, a human passes `cargo xtask check --allow-comments`, which lists the new comments instead of failing, or adds the `allow-comments` label to the PR. Agents never do either.

In CI the step is its own `comments` workflow (`cargo xtask comments`), which reruns whenever a label is added or removed and passes `--allow-comments` while the PR has that label. The `check` workflow always passes `--allow-comments`, so there step 2 only lists the comments; `comments` is the one that fails.

## Visual baselines

Screenshot baselines live in `e2e/tests/__screenshots__/` and are compared with zero pixel tolerance. They only ever come from the Linux container ([ADR 0005](docs/adr/0005-visual-baselines-only-from-the-pinned-container.md)), because WebKit renders text differently on a Mac. When a change is meant to move pixels:

```sh
cargo xtask e2e --update-snapshots   # regenerate, then review the PNGs in the diff
cargo xtask pr-shots [--base <branch>]  # before/after pairs for the PR, in target/pr-shots/
```

Every `ui` component's named examples render at `/_playground` in builds with the `test-support` feature, and each one has a baseline.

## Running the app

`chalkbook serve` applies migrations and then serves the app. It reads `HOST` (default `127.0.0.1`), `PORT` (default `3000`) and `DATABASE_PATH` (required). It never creates a missing database unless you pass `--init-db` (or set `CHALKBOOK_INIT_DB=1`), because in production a missing database means the restore from the backup didn't happen. When migrations are pending on a database that has data, it first copies it into `pre-migrate/` next to it, keeping the last 3. The stylesheet is served from an asset bundle next to the binary. `cargo xtask e2e` builds the binary and that bundle, so after it has run:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook serve --init-db
```

The `test-support` feature is test and agent tooling, never in the production build: fixtures, the `fixtures` subcommand, `/_playground`, `--frozen-clock`, `POST /_clock` (which moves a frozen clock to `now=<Unix milliseconds>`), the cheapest Argon2 parameters for new password hashes, and a plain `session` cookie in place of `__Host-session` (ADR 0009). Builds read the committed `.sqlx/` metadata (`SQLX_OFFLINE=true` in `.cargo/config.toml`), so they never need a database.

Sign-up needs an invite. The admin makes them, and each code works once within 14 days:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook invite create --count 3
```

It prints each code with its `/signup?invite=CODE` link. There's no self-serve password reset: the login page tells people to contact the admin, who sets a new one:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook user set-password someone@example.com
DATABASE_PATH=chalkbook.db target/debug/chalkbook user delete someone@example.com
```

`set-password` prompts for the password and logs the user out everywhere. `delete` removes the user and everything they own, without asking first.

To click through it, by hand or with the Playwright MCP that `.mcp.json` configures (WebKit at iPhone 15):

```sh
cargo xtask dev --fixture invites
```

This builds with `test-support`, loads the named fixture into a fresh database in `target/dev/` under the user `dev`, and serves it on a free port with a frozen clock. Once it's listening it prints the URL, the user's email and password, and the fixture's handle as JSON on stdout. The JSON also has an unused `invite` code and its `signup` link, which the log on stderr shows too. `chalkbook fixtures list` shows the fixtures; without `--fixture` the database starts with only that invite.

## Layout

| Path | Holds |
|---|---|
| `crates/domain` | Value types (`domain::model`) and computations as free functions. Pure. |
| `crates/db` | Migrations and every sqlx query, grouped by aggregate and scoped by user. |
| `crates/ui` | Every component and all styling: the Tailwind theme, the self-hosted font, the app icon, the document shell, the layout primitives and each component's named examples. |
| `crates/web` | Pages, routes, shards, procedures, auth, `/_playground` (with `test-support`), and the `chalkbook` binary. No styling. |
| `crates/fixtures` | Named seed states shared by Rust tests, Playwright and agents: `chalkbook fixtures load <name> --db <file> --user <name>` prints a handle as JSON. |
| `crates/boundaries` | A `syn` test enforcing the rules the compiler can't check. |
| `crates/xtask` | The task runner. |
| `deploy/` | The production entrypoint, Litestream's config and installer, and the restore drill. With `Dockerfile` and `fly.toml` at the root. |
| `e2e/` | Playwright tests: WebKit at iPhone 15 size, and the visual baselines. The only Node package. |
| `.sqlx/` | Offline query metadata, so builds never need a database. |

## Docs

- [`GLOSSARY.md`](GLOSSARY.md): the domain language. Workout, Session, Set and so on mean exactly what it says.
- [`docs/adr/`](docs/adr/): architecture decisions.
- [`docs/runbook.md`](docs/runbook.md): running production at `chalkbook.fly.dev`. Every push to `main` that passes the gate deploys, and a weekly workflow restores the backup to prove it works.
- [`AGENTS.md`](AGENTS.md): instructions for coding agents, including the PR policy.
- [`.claude/skills/open-pr`](.claude/skills/open-pr/SKILL.md): how a PR is opened, and [`.github/pull_request_template.md`](.github/pull_request_template.md): what it contains.

## Licence

[GPL-2.0-or-later](LICENSE).
