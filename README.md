# Chalkbook

A gym training log, designed for iPhone.

Between sets you don't want to dig through old notes. Chalkbook puts what you did last time and your best on the screen as you log each set, so you can decide what to aim for today in a glance and get back to lifting.

- **Log sets the way you train them.** Load, reps and RPE, across four set types: Straight, Backoff, Myo-rep and To Failure. Mix them in one Exercise.
- **See your history while you train.** Last Time and Best sit beside every Exercise, and Same as last fills a set in with one tap.
- **Plan Workouts, or don't.** Build a Workout once and begin Sessions from it, or log an ad hoc Session and save it as a Workout afterwards.
- **Track progress.** Each Exercise gets its recent Sessions and charts, and Progress shows your weekly Workload.
- **It doesn't coach.** Chalkbook shows history and does the arithmetic, like the Load for a Backoff Set. It never tells you what to lift next.

It's built for a small group of friends: sign-up to the hosted version at `chalkbook.fly.dev` is by invite.

> **Status:** in progress. Sign-up, Exercises and the Workout editor work today. Logging Sessions and the rest are being built in the slices tracked under [Chalkbook v1](https://github.com/p-jackson/chalkbook/issues/23).

## Using Chalkbook

1. **Get an invite.** Ask the admin for a sign-up link. It works once, within 14 days.
2. **Sign up.** Open the link on your iPhone in Safari and choose an email and password.
3. **Add it to your Home Screen.** In Safari, tap Share (in the ••• menu if you don't see it), then **Add to Home Screen**. Leave **Open as Web App** on and tap **Add**. Chalkbook then opens full screen from its own icon, like an app, and keeps you logged in.
4. **Find your way around.** The tab bar at the bottom has:
   - **Today**: the Session you're training now.
   - **Sessions**: everything you've logged.
   - **Workouts**: your plans.
   - **Progress**: your Exercises and how they're going.

Forgot your password? There's no reset email: ask the admin to set a new one.

## Developing

Chalkbook is a server-rendered Rust app built on [Topcoat](https://github.com/tokio-rs/topcoat), with SQLite through sqlx. It runs on one fly.io Machine at `chalkbook.fly.dev`, backed up with Litestream.

Words like Session, Workout and Load mean exactly what [`GLOSSARY.md`](GLOSSARY.md) says, in the code as well as in the UI.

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

On first run it installs the npm packages and Playwright's WebKit. If a cargo tool is missing, it stops and prints the command to install it. Its rules, such as no new comments, are in [`AGENTS.md`](AGENTS.md).

### Running the app

The quickest way in is `cargo xtask dev`:

```sh
cargo xtask dev --fixture invites
```

This builds with `test-support`, loads the named fixture into a fresh database in `target/dev/` under the user `dev`, and serves it on a free port with a frozen clock. Once it's listening it prints the URL, the user's email and password, and the fixture's handle as JSON on stdout. The JSON also has an unused `invite` code and its `signup` link, which the log on stderr shows too. `chalkbook fixtures list` shows the fixtures; without `--fixture` the database starts with only that invite. You can click through it by hand, or with the Playwright MCP that `.mcp.json` configures (WebKit at iPhone 15).

To run the binary yourself, `chalkbook serve` applies migrations and then serves the app. It reads `HOST` (default `127.0.0.1`), `PORT` (default `3000`) and `DATABASE_PATH` (required). It never creates a missing database unless you pass `--init-db` (or set `CHALKBOOK_INIT_DB=1`), because in production a missing database means the restore from the backup didn't happen. When migrations are pending on a database that has data, it first copies it into `pre-migrate/` next to it, keeping the last 3. The stylesheet is served from an asset bundle next to the binary. `cargo xtask e2e` builds the binary and that bundle, so after it has run:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook serve --init-db
```

The `test-support` feature is test and agent tooling, never in the production build: fixtures, the `fixtures` subcommand, `/_playground`, `--frozen-clock`, `POST /_clock` (which moves a frozen clock to `now=<Unix milliseconds>`), the cheapest Argon2 parameters for new password hashes, and a plain `session` cookie in place of `__Host-session` ([ADR 0009](docs/adr/0009-logins-are-our-rows-on-topcoats-session-tokens.md)). Builds read the committed `.sqlx/` metadata (`SQLX_OFFLINE=true` in `.cargo/config.toml`), so they never need a database.

#### Admin commands

Sign-up needs an invite. The admin makes them, and each code works once within 14 days:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook invite create --count 3
```

It prints each code with its `/signup?invite=CODE` link. There's no self-serve password reset: the login page tells people to contact the admin, who sets a new one:

```sh
DATABASE_PATH=chalkbook.db target/debug/chalkbook user set-password someone@example.com
DATABASE_PATH=chalkbook.db target/debug/chalkbook user delete someone@example.com
```

`set-password` prompts for the password and logs the user out everywhere. `delete` removes the user and everything they own, without asking first. In production they run over `fly ssh console`: see the [runbook](docs/runbook.md#admin-commands).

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
- [`docs/runbook.md`](docs/runbook.md): running production at `chalkbook.fly.dev`, including the admin commands. Every push to `main` that passes the gate deploys, and a weekly workflow restores the backup to prove it works.
- [`AGENTS.md`](AGENTS.md): instructions for coding agents: the gate, the no-comments rule, visual baselines and the PR policy.
- [`.claude/skills/open-pr`](.claude/skills/open-pr/SKILL.md): how a PR is opened, and [`.github/pull_request_template.md`](.github/pull_request_template.md): what it contains.

## Licence

[GPL-2.0-or-later](LICENSE).
