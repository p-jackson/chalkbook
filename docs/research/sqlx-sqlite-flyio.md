# Research: sqlx + SQLite on fly.io

Answers issue #3 (wayfinder map #1). Researched 2026-12-05 against primary sources: sqlx
source and changelog at tag `v0.9.1`, sqlx-cli source, sqlite.org, docs.fly.io, litestream.io and
the Litestream source at tag `v0.5.19`. Each claim links to the source it comes from. Items marked
**Recommendation** are my own conclusions for this project. They are not claims made by the sources.

## TL;DR

- **Versions.** sqlx **0.9.1** (crates.io, published 2026-11-18). Its MSRV is Rust **1.94.0**. The
  repo moved to `transact-rs/sqlx`. Litestream is at **v0.5.19** (2026-12-02). **LiteFS** is beta
  and pre-1.0. Fly lists it as "outside our scope of support". Its last release, v0.5.14, shipped
  in April 2025. LiteFS Cloud was sunset in 2024. Don't use LiteFS for this app.
- **Compile-time checks without a DB.** Commit the `.sqlx/` directory that `cargo sqlx prepare`
  produces. Set `SQLX_OFFLINE=true` through `.cargo/config.toml` `[env]`. With that, `cargo
  build/test/clippy` never touches a database, in CI, in agent sandboxes or in rust-analyzer. With
  SQLite, the drift check (`cargo sqlx prepare --check`) needs no server either. It runs against a
  throwaway `.db` file built from `migrations/`, so the whole verification is one offline command.
- **Migrations.** Embed them with `sqlx::migrate!()` and run them at app startup. On Fly, the
  `release_command` runs in a temporary machine **with no volumes**, so it can't migrate the DB.
  Use sqlx-cli only for local dev, `prepare`, and the check script.
- **SQLite settings in sqlx.** sqlx **does not set WAL by default**, so set
  `journal_mode(Wal)` explicitly. Also set `synchronous(Normal)`. sqlx already defaults to
  `foreign_keys=ON` and `busy_timeout=5s`. For read-then-write transactions, use
  `pool.begin_with("BEGIN IMMEDIATE")`, because a busy timeout can't save a deferred transaction
  that has to upgrade to a write.
- **Fly topology.** Run exactly one Machine with one volume, with `fly deploy --ha=false`. Never
  `fly scale count 2`: it gives the second machine an *empty* volume. Expect a few seconds of
  downtime on every deploy, because canary and blue-green deploys are not allowed with volumes.
- **Backups.** Use Litestream (`replicate -exec`) to Tigris, restore on boot with
  `-if-db-not-exists -if-replica-exists`, and raise `snapshot.retention`, which defaults to only
  **24h**. Keep Fly's daily volume snapshots (on by default, 5-day retention) as a second layer.
  Set `kill_timeout` to 30s or more, so that Litestream's final sync on shutdown isn't cut off by
  Fly's 5s default.

---

## Part 1: sqlx compile-time checked queries with SQLite

### 1.1 Current version and what changed in 0.9

- sqlx 0.9.1 is the latest stable release on crates.io (published 2026-11-18). sqlx-cli is also
  0.9.1. 0.9.0 was published 2026-05-21 ([crates.io API](https://crates.io/api/v1/crates/sqlx)).
- The project moved to the `transact-rs` GitHub organization
  ([CHANGELOG 0.9.0, "New Github Organization"](https://github.com/transact-rs/sqlx/blob/v0.9.1/CHANGELOG.md)).
- MSRV for the 0.9 cycle is **1.94.0** (CHANGELOG 0.9.0 "Breaking"; `rust-version = "1.94.0"` in
  [Cargo.toml](https://github.com/transact-rs/sqlx/blob/v0.9.1/Cargo.toml)). Edition 2024 is fine.
- The `Cargo.lock` is no longer tracked upstream, so `cargo install --locked sqlx-cli` "will no
  longer work" (CHANGELOG 0.9.0).
- Breaking changes relevant here (all from CHANGELOG 0.9.0):
  - `query*()` functions now take `impl SqlSafeStr`, which is implemented only for `&'static str`
    and `AssertSqlSafe`. Dynamic SQL must be wrapped in `AssertSqlSafe(...)` (#3723).
  - The new `sqlx.toml` per-crate config (type overrides, migrations table and directory, hashing
    options) requires the `sqlx-toml` feature. sqlx-cli enables it by default, but the `sqlx`
    library does **not** (#3383).
  - `offline` became optional (#4077). The `macros` feature still turns it on for every driver
    (`macros = [..., "sqlx-sqlite?/offline"]` in
    [Cargo.toml](https://github.com/transact-rs/sqlx/blob/v0.9.1/Cargo.toml)), so a normal
    `features = ["sqlite", "macros", "migrate", ...]` setup gets offline support.
  - SQLite: `libsqlite3-sys` is now a version range. Extension loading is `unsafe` and sits
    behind new non-default features (#3928).
  - SQLite gained `-- no-transaction` migrations (#4015).
- 0.9.1 added an `AI_POLICY.md`: sqlx does not accept issues or PRs authored primarily by agents,
  or commits attributed to Claude or other agents (CHANGELOG 0.9.1). This matters if we ever file
  upstream bugs from an agent session.

### 1.2 How the macros decide between live DB and offline data

From [`sqlx-macros-core/src/query/mod.rs` `expand_input`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-macros-core/src/query/mod.rs#L73-L120):

1. If `SQLX_OFFLINE` is unset or false **and** `DATABASE_URL` is non-empty, the macro connects
   to the database and runs `describe` on the query (live mode).
2. Otherwise it looks for `query-<hash of SQL text>.json` in `SQLX_OFFLINE_DIR`, then
   `<crate>/.sqlx`, then `<workspace root>/.sqlx`.
3. If no file is found, compilation fails with "`SQLX_OFFLINE=true` but there is no cached data
   for this query, run `cargo sqlx prepare`…".

Consequences:

- `DATABASE_URL`, including one read from a `.env` file, **takes precedence over `.sqlx`**
  unless `SQLX_OFFLINE=true` is set
  ([sqlx-cli README, "Force building in offline mode"](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-cli/README.md)).
  A stale local dev DB therefore produces confusing compile errors, even though `.sqlx` is
  correct.
- Cache files are keyed by the **exact SQL text**. Any edit to a query string needs a fresh
  `prepare`.
- Requirements for checked queries: the SQL must be a string literal (or a `+` concatenation of
  literals), and the DB type is fixed by the URL scheme used at prepare time
  ([`src/macros/mod.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/src/macros/mod.rs),
  "Requirements").

### 1.3 `cargo sqlx prepare` and `--check`

From the [sqlx-cli README](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-cli/README.md) and
[`sqlx-cli/src/prepare.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-cli/src/prepare.rs):

- `cargo sqlx prepare` (it must be invoked as `cargo sqlx`) touches the crates that use
  `sqlx-macros` and runs `cargo check` with `SQLX_OFFLINE=false`, `SQLX_OFFLINE_DIR=<dir>` and
  `DATABASE_URL`. It then writes `query-*.json` into `.sqlx/`. Only `query-*.json` files are
  deleted when regenerating. **Check `.sqlx/` into git.**
- Queries behind `cfg(test)` or feature flags are only captured if those are compiled. Use
  `cargo sqlx prepare -- --all-targets --all-features` (README, "Include queries behind feature
  flags").
- `prepare --check` regenerates into `target/sqlx-prepare-check` and compares the results as JSON:
  - A query that is missing from `.sqlx` is an **error**.
  - A differing file is an **error**.
  - A file in `.sqlx` that is no longer used is only a **warning** ("potentially unused
    queries"), so stale files can pile up unless `prepare` is re-run
    ([prepare.rs L105-L157](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-cli/src/prepare.rs#L105-L157)).
- `--check` still needs a database whose schema matches. It recompiles against `DATABASE_URL`.
  With SQLite that is just a file.
- sqlx-cli creates SQLite databases in **WAL mode** by default (`--sqlite-create-db-wal`, default
  `true`, [`opt.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-cli/src/opt.rs)).
  `sqlx database setup` "Creates the database specified in your DATABASE_URL and runs any pending
  migrations" (same file).
- Install a SQLite-only CLI:
  `cargo install sqlx-cli --no-default-features --features sqlite` (README lists
  `sqlite-unbundled` and the TLS feature variants). **Recommendation:** pin it with
  `--version 0.9.1` to match the library, since `--locked` no longer works.

### 1.4 Nullability and typing gotchas specific to SQLite

From [`src/macros/mod.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/src/macros/mod.rs) and
[`sqlx-sqlite/src/type_checking.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/type_checking.rs):

- Output nullability for SQLite comes from `NOT NULL` constraints on table columns, plus stepping
  through `EXPLAIN` output. Inference is "more fragile" than MySQL's. A `NOT NULL` column brought
  in by a `LEFT JOIN` can still be NULL, and a wrong inference surfaces **at runtime** as
  `UnexpectedNull`. Fix this with column overrides: `col as "col?"` (nullable), `"col!"`
  (not-null), `"col: Type"` (type).
- **Bind-parameter nullability is never checked.** Binding `None` into a `NOT NULL` column
  compiles and then fails at runtime. SQLite bind types are only weakly checked
  (`ParamChecking::Weak`).
- Declared-type mapping
  ([`type_info.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/type_info.rs#L92-L119)):
  `BOOLEAN`/`BOOL` maps to `bool`, `INT4` to `i32`, any other `*INT*` to `i64`,
  `DATETIME`/`TIMESTAMP` to a datetime type, and `DATE`/`TIME` to their types.
- **STRICT tables vs. sqlx inference (trade-off).** `STRICT` tables (SQLite 3.37.0+) allow only
  `INT, INTEGER, REAL, TEXT, BLOB, ANY` and reject values that can't be converted losslessly
  ([sqlite.org/stricttables.html](https://www.sqlite.org/stricttables.html)). This gives real
  type safety at write time. However, you then cannot declare `BOOLEAN` or `DATETIME`, so sqlx
  infers `i64`/`String`, and booleans and timestamps need `as "x: bool"` style overrides.
  **Recommendation:** use STRICT tables, because correctness matters here, and keep the overrides
  in a few query helpers. Alternatively, use non-STRICT tables with `CHECK` constraints. This is a
  decision for the schema ticket.
- Datetimes: `DateTime<Tz>` encodes as RFC 3339 *with* an offset, but SQLite's
  `CURRENT_TIMESTAMP`/`datetime()` produce `YYYY-MM-DD HH:MM:SS` without one. Comparisons are
  lexicographic string comparisons, so mixing the two formats breaks ordering
  ([`sqlx-sqlite/src/types/mod.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/types/mod.rs)).
  **Recommendation:** pick one representation (for example INTEGER unix seconds, or app-generated
  RFC 3339 UTC) and never use `DEFAULT CURRENT_TIMESTAMP`.
- `u64` cannot be encoded for SQLite (same file).

### 1.5 Migrations: embedded vs. CLI

- `sqlx::migrate!("./migrations")` embeds the migrations into the binary as a static `Migrator`.
  The path is relative to the crate root
  ([`src/macros/mod.rs` `migrate!`](https://github.com/transact-rs/sqlx/blob/v0.9.1/src/macros/mod.rs)).
- **Pitfall: new migration files don't trigger a rebuild.** The macro can only make rustc watch
  *existing* files. Add a `build.rs` with `println!("cargo:rerun-if-changed=migrations");`, which
  `sqlx migrate build-script` generates (same doc).
- **Pitfall: checksums.** `Migrator::run` validates that applied migrations haven't changed.
  Editing an applied migration gives "migration {0} was previously applied but has been modified",
  and a deleted one gives "…previously applied but is missing"
  ([`migrate/error.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-core/src/migrate/error.rs),
  [`migrator.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-core/src/migrate/migrator.rs)).
  If the app runs migrations on boot, this **crash-loops the deploy**. Line endings are part of
  the hash, so add `*.sql text eol=lf` to `.gitattributes` (`migrate!` docs).
- On SQLite, each migration plus its bookkeeping row runs in **one transaction**. `lock()` is a
  no-op on SQLite, so there is no cross-process migration lock
  ([`sqlx-sqlite/src/migrate.rs` L149-L175](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/migrate.rs#L149-L175)).
  That is fine with a single machine. A file starting with `-- no-transaction` runs outside a
  transaction ([`source.rs` L274](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-core/src/migrate/source.rs#L274)).
- **Pitfall: table rebuilds plus `foreign_keys=ON` can delete data.** SQLite `ALTER TABLE` can
  only rename, add a column, drop a column (with many restrictions) and, since 3.53, set or drop
  `NOT NULL`. Anything else needs the 12-step "create new_X, copy, drop X, rename" procedure. Its
  first step is to turn foreign keys **off before** starting the transaction
  ([lang_altertable.html](https://www.sqlite.org/lang_altertable.html)). But
  `PRAGMA foreign_keys` "is a no-op within a transaction"
  ([pragma.html](https://www.sqlite.org/pragma.html#pragma_foreign_keys)). With FKs on,
  `DROP TABLE` on a parent "performs an implicit DELETE", which can fire `ON DELETE CASCADE` on
  child rows ([foreignkeys.html §5](https://www.sqlite.org/foreignkeys.html)). sqlx turns FKs on
  by default and wraps migrations in a transaction. So a rebuild migration of a parent table must
  be a `-- no-transaction` migration that runs `PRAGMA foreign_keys=OFF; BEGIN; …;
  PRAGMA foreign_key_check; COMMIT; PRAGMA foreign_keys=ON;` itself.
  **Recommendation:** add a test that runs all migrations against a seeded DB and asserts that
  row counts survive.
- **Recommendation:** embed the migrations and run `MIGRATOR.run(&pool)` at startup, before
  binding the HTTP listener. Don't use Fly's `release_command` for this: it "has no volumes
  attached" ([fly.toml reference](https://docs.fly.io/reference/configuration/)). sqlx-cli
  (`migrate add`, `database setup`) is a dev tool only.

### 1.6 Tests: `#[sqlx::test]` needs no DB server for SQLite

[`src/macros/test.md`](https://github.com/transact-rs/sqlx/blob/v0.9.1/src/macros/test.md) and
[`sqlx-sqlite/src/testing/mod.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/testing/mod.rs):

- For SQLite, `#[sqlx::test]` does **not** require `DATABASE_URL`. Each test gets a fresh file
  at `target/sqlx/test-dbs/<test path>.sqlite`. If a `migrations/` directory exists, it is
  applied automatically (or use `migrator = "crate::MIGRATOR"`). Fixtures are supported.
- The checked macros inside the test bodies still resolve through `.sqlx` or `DATABASE_URL` at
  compile time, the same as in app code.

### 1.7 Recommended setup for CI and agents ("one offline command")

**Recommendation**, derived from §1.2 to §1.6:

1. Commit `.sqlx/`. Add `SQLX_OFFLINE = "true"` under `[env]` in `.cargo/config.toml`.
   - Cargo's `[env]` applies to rustc invocations, and "by default … will not override values
     that already exist in the environment"
     ([Cargo config reference](https://doc.rust-lang.org/cargo/reference/config.html#env)).
   - `cargo sqlx prepare` explicitly passes `SQLX_OFFLINE=false`, so it still works (prepare.rs
     L189-L194).
   - Plain `cargo build/test/clippy` never needs a DB, so agent sandboxes, CI and rust-analyzer
     all work with no setup.
2. Write one check command (a `just check`, a `cargo xtask check` or a `scripts/check`) that runs:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings     # offline via .sqlx
   cargo test --all-targets                      # sqlx::test makes its own SQLite files
   # drift check: build a scratch DB from migrations, then verify .sqlx matches
   export DATABASE_URL=sqlite:target/sqlx-check.db
   rm -f target/sqlx-check.db*
   sqlx database setup
   cargo sqlx prepare --check -- --all-targets
   ```

   Every step is local and offline. The only extra tool is `sqlx-cli`, pinned to 0.9.1.
3. Add a companion `scripts/prepare` that runs the same scratch-DB setup and then
   `cargo sqlx prepare -- --all-targets`, so an agent that changes SQL or migrations has one
   command to refresh `.sqlx/`.
4. Keep `.env` free of `DATABASE_URL`, or keep it but rely on `SQLX_OFFLINE=true`, so that a stale
   local DB can't shadow `.sqlx` (§1.2).

---

## Part 2: running a single-machine SQLite app on fly.io

### 2.1 Volumes: what you actually get

From [Fly Volumes overview](https://docs.fly.io/volumes/overview),
[snapshots](https://docs.fly.io/volumes/snapshots/) and the
[fly.toml reference](https://docs.fly.io/reference/configuration/):

- A volume is "a slice of an NVMe drive on the same physical server as the Machine". It attaches
  to **one** Machine. Fly "does not automatically replicate data among the volumes". If the drive
  fails, "that instance of your app goes down".
- With one Machine and one volume you get downtime on host or network failure "and whenever you
  deploy". Fly says "Always provision at least two volumes per app". That advice assumes app-level
  replication, which a single-writer SQLite app doesn't have.
- Snapshots: daily, block-level, "enabled by default", retained **5 days** by default
  (configurable 1 to 60 via `snapshot_retention` in `[mounts]`). On-demand snapshots use
  `fly volumes snapshots create <vol>`. A restore creates a *new* volume with
  `fly volumes create <name> --snapshot-id <id> -s <size>`. Fly says to have "other methods to
  back up or replicate your data". The docs do not say whether snapshots are crash-consistent.
  SQLite in WAL mode recovers from crash-consistent images, but **verify with
  `PRAGMA integrity_check` after any snapshot restore**.
- Volumes can grow (`auto_extend_size_*`) but never shrink. The default size is 1GB and the
  maximum 500GB.

### 2.2 Deploy behaviour and what goes wrong

- **Only one Machine.**
  - `fly launch`/`fly deploy` creates "only one Machine if the process group has volumes mounted"
    ([App availability](https://docs.fly.io/apps/app-availability)). Use `--ha=false` to make
    this explicit.
  - `fly scale count` "creates new empty volumes … and does not copy or move any data"
    ([Scale count](https://docs.fly.io/apps/scale-count)). A second machine would get an
    **empty DB**, and Fly Proxy would load-balance users across two diverging databases. Never
    scale above 1.
- **Downtime on each deploy.**
  - `rolling` is the default. `canary` and `bluegreen` "cannot be used for Machines with attached
    volumes" (fly.toml reference). With one machine, the rolling deploy stops it, swaps the image
    and starts it again.
  - **Recommendation:** keep startup fast (migrations plus pool open). Add an HTTP `[checks]`
    health endpoint. Accept a few seconds of 502s.
- **Migrations can't run in `release_command`.** It runs in "a temporary Machine … no volumes
  attached" (fly.toml reference; also
  [Deploy docs](https://docs.fly.io/launch/deploy)). Run them in-process at boot (§1.5).
- **Shutdown.**
  - Fly sends `SIGINT` by default, with a `kill_timeout` of **5s** (max 300s), after which the
    process is killed (fly.toml reference).
  - Litestream forwards the signal it receives to the `-exec` child, waits for it, then does a
    final sync. Its overall shutdown timeout is 30s, and the shutdown-sync timeout is also 30s
    ([`cmd/litestream/replicate.go` L76-L158](https://github.com/benbjohnson/litestream/blob/v0.5.19/cmd/litestream/replicate.go#L76-L158),
    [`main.go` L384](https://github.com/benbjohnson/litestream/blob/v0.5.19/cmd/litestream/main.go#L384),
    [`store.go` L40](https://github.com/benbjohnson/litestream/blob/v0.5.19/store.go#L40)).
  - **Recommendation:** set `kill_timeout = 30` or more, and make the Rust app handle both
    SIGINT and SIGTERM with a graceful shutdown that closes the pool.
- **Data on the wrong filesystem.** Only the volume persists. The fly.toml reference describes the
  root filesystem as "ephemeral and will not be persisted across restarts or updates" unless
  `persist_rootfs` says otherwise. A DB path that isn't under the `[mounts] destination` silently
  loses data on every deploy. **Recommendation:** have the app refuse to start if the DB path is not on the
  mount, or check this in a health check.
- **The volume isn't available at build time** (Volumes overview), so don't try to seed or migrate
  during the Docker build.
- **Never put the DB on a network filesystem**, and never separate the DB file from its `-wal`
  file. "WAL does not work over a network filesystem". A DB "separated from its WAL file" may lose
  committed transactions or become corrupt ([wal.html](https://www.sqlite.org/wal.html);
  [howtocorrupt.html §1.3–1.4](https://www.sqlite.org/howtocorrupt.html)). Copying only `app.db`
  out of the volume, or deleting `-wal`/`-shm` while the app runs, is the classic way to do this.
  Use `VACUUM INTO` or `sqlite3_rsync` for ad-hoc copies (howtocorrupt.html §1.2).

### 2.3 SQLite and WAL settings in sqlx

From [`sqlx-sqlite/src/options/mod.rs`](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-sqlite/src/options/mod.rs#L114-L215)
and [sqlite.org/pragma.html](https://www.sqlite.org/pragma.html):

| Setting | sqlx default | Recommendation |
|---|---|---|
| `journal_mode` | **not set** ("to avoid unintentionally changing a database into or out of WAL mode"). sqlx-cli-created DBs are WAL | `.journal_mode(SqliteJournalMode::Wal)`. WAL "is persistent" once set ([wal.html](https://www.sqlite.org/wal.html)). Litestream requires WAL ([tips](https://litestream.io/tips/)) |
| `synchronous` | FULL (SQLite default) | `.synchronous(SqliteSynchronous::Normal)`. "WAL mode is safe from corruption with synchronous=NORMAL" but "might roll back following a power loss". For our scale, keeping FULL is also affordable, so it's a judgement call. Litestream's tips recommend NORMAL |
| `foreign_keys` | **ON** (SQLite's own default is off) | keep ON. Mind the migration pitfall in §1.5 |
| `busy_timeout` | 5s | keep. Litestream recommends 5000ms |
| `create_if_missing` | false | `true` in prod, so that a fresh volume boots |
| `optimize_on_close` | disabled | SQLite advises long-lived connections to run `PRAGMA optimize=0x10002` on open and `PRAGMA optimize` periodically ([pragma.html#pragma_optimize](https://www.sqlite.org/pragma.html#pragma_optimize)) |

**Write contention: the pitfall that busy_timeout doesn't fix.** A `BEGIN` (DEFERRED) transaction
that reads first and then writes must upgrade its lock. If another connection wrote in between,
the write fails with `SQLITE_BUSY`/`SQLITE_BUSY_SNAPSHOT`, and SQLite may skip the busy handler
to avoid deadlock ([lang_transaction.html](https://www.sqlite.org/lang_transaction.html),
[rescode.html#busy_snapshot](https://www.sqlite.org/rescode.html#busy_snapshot),
[c3ref/busy_handler](https://www.sqlite.org/c3ref/busy_handler.html)). With `BEGIN IMMEDIATE`,
"if it succeeds … no subsequent operations … will return SQLITE_BUSY" (rescode.html).
sqlx ≥ 0.8.4 has `Pool::begin_with(statement)`
([`pool/mod.rs` L391](https://github.com/transact-rs/sqlx/blob/v0.9.1/sqlx-core/src/pool/mod.rs#L391)).
**Recommendation:** use `pool.begin_with("BEGIN IMMEDIATE")` for every transaction that writes.
Alternatively, keep a dedicated write pool with `max_connections(1)` and a larger read pool.

Checkpoints: SQLite auto-checkpoints at 1000 WAL pages. A continuously busy reader can starve
checkpoints so that the WAL "grow[s] without bound" ([wal.html](https://www.sqlite.org/wal.html)).
That isn't realistic at our scale. Litestream runs its own PASSIVE checkpoints every 1m, with an
emergency TRUNCATE at about 500MB ([config reference](https://litestream.io/reference/config/)).

### 2.4 Backups and restore

#### Litestream (recommended)

- **Status and version.** v0.5.19, released 2026-12-02
  ([GitHub releases](https://github.com/benbjohnson/litestream/releases)). The site calls v0.5.x
  "Actively maintained" ([litestream.io](https://litestream.io/)). Linux and macOS are supported.
- **What it is.** A separate process that streams WAL changes to object storage. It is
  asynchronous, so a crash can lose roughly the last `sync-interval`, which defaults to **1s**.
  On normal shutdown it tries to sync what is outstanding ([tips](https://litestream.io/tips/),
  [config](https://litestream.io/reference/config/)).
- **v0.5 changes to know** ([migration guide](https://litestream.io/docs/migration/)):
  - **Exactly one replica per DB** (`replica:`, not `replicas:`). For a second copy, use
    storage-layer replication.
  - Age encryption was removed.
  - Compaction levels default to 30s/5m/1h.
  - Retention moved to a root `snapshot:` block.
  - v0.3 backups are auto-detected on restore from v0.5.7.
- **Retention pitfall.** `snapshot.interval` and `snapshot.retention` both default to **24h**
  ([config reference](https://litestream.io/reference/config/)). The point-in-time restore window
  is therefore about one day unless you raise it. **Recommendation:** set `retention: 168h` or
  more.
- **Tigris on Fly** ([guide](https://litestream.io/guides/tigris/)):
  - `fly storage create --app <app>` injects the credentials as secrets. Then use
    `endpoint: fly.storage.tigris.dev`, `region: auto`.
  - Tigris settings are auto-detected from v0.5.4 on.
  - **Don't** set the endpoint with `AWS_ENDPOINT_URL_S3`, because that skips the
    auto-detection.
- **Process model.**
  - Use `litestream replicate -exec "<app>"` (or `exec:` in config). "Litestream will exit when
    the child process exits" ([replicate reference](https://litestream.io/reference/replicate/),
    [Docker guide](https://litestream.io/guides/docker/)).
  - Only one Litestream instance may replicate a given DB, and there must be a single writer
    (Docker guide).
- **Restore on boot.** Run this in the entrypoint before `replicate -exec`:
  `litestream restore -if-db-not-exists -if-replica-exists /data/app.db`. Both flags turn the
  "nothing to do" cases into exit 0. `-timestamp`/`-txid` give point-in-time restore at LTX file
  boundaries. `-integrity-check quick|full` validates the result
  ([restore reference](https://litestream.io/reference/restore/)).
  **Pitfall:** `-if-replica-exists` also returns 0 when the bucket or path is *misconfigured*.
  The app then boots with an empty DB and starts replicating that. Log and alert on "restored
  nothing", and consider failing the boot if the volume is empty but a marker secret says data
  should exist.
- **Deleting or resetting a DB.** Delete the `-wal` and `-shm` files with it, and run
  `litestream reset` (or delete `.<db>-litestream`), because Litestream doesn't track deletions
  ([tips](https://litestream.io/tips/)).
- **Recommendation: a restore drill.** A scheduled CI job (or a weekly manual step) that runs
  `litestream restore -o /tmp/drill.db -integrity-check full <replica-url>` and checks row
  counts. A backup that has never been restored doesn't count.

#### Fly volume snapshots (keep as a second layer)

Snapshots are on by default and kept for 5 days (§2.1). They cost only snapshot storage. They are
coarse (daily), restore to a *new* volume, and Fly says they are not enough on their own.
**Recommendation:** raise `snapshot_retention` to 14 to 30 days and treat snapshots as the
fallback if Litestream is misconfigured.

#### LiteFS (not recommended)

- **Status.** README badge "status-beta". Fly's docs say it is "pre-1.0 so APIs may change and
  features could be removed" and "LiteFS is outside our scope of support … Use with caution"
  ([docs.fly.io/litefs](https://docs.fly.io/litefs/),
  [README](https://github.com/superfly/litefs)).
- **Activity.** The last release is v0.5.14, from 2025-04-22. The only commit since then is a
  2026-10-30 CODEOWNERS change ([commits](https://github.com/superfly/litefs/commits/main)). The
  author said in a quoted Fly community answer: "There's not a plan at the moment to do
  significant work on LiteFS"
  ([community.fly.io/t/23883](https://community.fly.io/t/what-is-the-status-of-litefs/23883)).
- **LiteFS Cloud.** Its managed backups were announced 2024-07-15 as available "until October 15,
  2024". The same post points to Litestream to Tigris for backups
  ([Sunsetting LiteFS Cloud](https://community.fly.io/t/sunsetting-litefs-cloud/20829)).
- **Conclusion.** LiteFS solves multi-node read replicas, which we don't need. It adds a FUSE layer
  and has no vendor support. Skip it.

### 2.5 Sketch of the recommended Fly config

**Recommendation.** This is illustrative, not tested. It assembles the documented settings above.

```toml
# fly.toml
kill_signal  = "SIGINT"   # Fly default; app and Litestream both handle it
kill_timeout = 30         # let Litestream finish its shutdown sync (default 5s is too short)

[deploy]
  strategy = "rolling"    # only option that works with volumes and 1 machine

[[mounts]]
  source = "data"
  destination = "/data"
  snapshot_retention = 14

[env]
  DATABASE_URL = "sqlite:///data/app.db"

[checks.health]
  type = "http"
  port = 8080
  path = "/healthz"
```

```sh
# entrypoint (the image's CMD), with litestream pinned to v0.5.19 in the Dockerfile
litestream restore -if-db-not-exists -if-replica-exists /data/app.db
exec litestream replicate -exec "/app/server"
```

```yaml
# /etc/litestream.yml
snapshot:
  interval: 24h
  retention: 168h
dbs:
  - path: /data/app.db
    replica:
      type: s3
      bucket: ${BUCKET_NAME}
      path: app.db
      endpoint: fly.storage.tigris.dev
      region: auto
```

Deploy with `fly deploy --ha=false`, and never use `fly scale count` above 1.

---

## Open questions and things not verified

- Fly does not document whether volume snapshots are crash-consistent. Verify with an actual
  restore plus `PRAGMA integrity_check`.
- The exact sqlx-cli ↔ sqlx version-compatibility rules for `.sqlx` JSON aren't documented.
  Pinning both to 0.9.1 is a precaution.
- Rolling-deploy downtime for a single machine wasn't measured. Measure it once the app exists.
- Tigris pricing and bucket-level versioning/replication (a possible "second copy" for v0.5's
  single-replica limit) weren't researched.
