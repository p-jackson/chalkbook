# Chalkbook

A gym training log for the iPhone. It records each Session: the Exercises, the sets with their Load, reps and RPE, and the four set types (Straight, Backoff, Myo-rep, To Failure). It also shows your history while you train (Last Time and Best), so you can decide what to aim for today. Chalkbook doesn't coach: it shows history and does arithmetic, but never suggests progression.

It's a server-rendered Rust app built on [Topcoat](https://github.com/tokio-rs/topcoat), with SQLite through sqlx, deployed to fly.io. It's for personal and friends-sized use, sign-up is by invite, and Loads are in kg only.

> **Status:** the skeleton. The workspace, the verification gate and CI are in place. The features are being built in the slices tracked under [Chalkbook v1](https://github.com/p-jackson/chalkbook/issues/23).

## Getting started

You need:

- [rustup](https://rustup.rs). `rust-toolchain.toml` pins the toolchain, and rustup installs it on first use.
- Node 24 or later, for the Playwright tests in `e2e/`.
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
2. clippy, with warnings as errors
3. `cargo deny check` (advisories, bans, licences, sources)
4. the production build (`web` without `test-support`)
5. migrations: none merged into `main` has changed, and `.sqlx/` matches the queries
6. the Rust tests: domain, db, web in-process, and the `boundaries` rules
7. `tsc` and eslint in `e2e/`
8. Playwright

For quicker loops while you work, use `cargo xtask lint`, `cargo xtask test` and `cargo xtask e2e [--project functional|visual]`.

## Running the app

`chalkbook serve` creates the database if it's missing, applies migrations, and then serves the app. It reads `HOST` (default `127.0.0.1`), `PORT` (default `3000`) and `DATABASE_PATH` (required). The stylesheet is served from an asset bundle next to the binary. `cargo xtask e2e` builds the binary and that bundle, so after it has run:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook serve
```

`cargo xtask dev --fixture <name>`, which serves a seeded database with a frozen clock, arrives with [sign-up and login](https://github.com/p-jackson/chalkbook/issues/26).

## Layout

| Path | Holds |
|---|---|
| `crates/domain` | Value types (`domain::model`) and computations as free functions. Pure. |
| `crates/db` | Migrations and every sqlx query, grouped by aggregate and scoped by user. |
| `crates/ui` | Every component and all styling: the Tailwind theme and the document shell. |
| `crates/web` | Pages, routes, shards, procedures, auth, and the `chalkbook` binary. No styling. |
| `crates/fixtures` | Named seed states shared by Rust tests, Playwright and agents. |
| `crates/boundaries` | A `syn` test enforcing the rules the compiler can't check. |
| `crates/xtask` | The task runner. |
| `e2e/` | Playwright tests: WebKit at iPhone 15 size. The only Node package. |
| `.sqlx/` | Offline query metadata, so builds never need a database. |

## Docs

- [`GLOSSARY.md`](GLOSSARY.md): the domain language. Workout, Session, Set and so on mean exactly what it says.
- [`docs/adr/`](docs/adr/): architecture decisions.
- [`AGENTS.md`](AGENTS.md): instructions for coding agents, including the PR policy.

## Licence

[GPL-2.0-or-later](LICENSE).
