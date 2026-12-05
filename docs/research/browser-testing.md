# Research: agent-driven browser testing for a server-rendered Rust app

Resolves [#5](https://github.com/p-jackson/workout-webapp/issues/5). Feeds [#13 Verification gate and testing strategy](https://github.com/p-jackson/workout-webapp/issues/13) and the "PR screenshot skill/template" item on the map.

Researched 2026-12-05 against primary sources: playwright.dev, the `microsoft/playwright*` repos, crates.io and docs.rs, GitHub Docs, the GitHub changelog, and the `cli/cli` source. Versions current at that date: Playwright 1.64.1, `@playwright/mcp` 0.0.86, `@playwright/cli` 0.1.25, `playwright-rs` 0.21.1, sqlx 0.9.1, `gh` 2.106.1, `actions/upload-artifact` v7.

## TL;DR

1. **Use Node Playwright Test (TypeScript) for e2e tests and visual regression.** Keep the Node footprint to one `e2e/` folder. The Rust bindings (`playwright-rs`) are usable and active, but they have no test runner: no projects, no `--update-snapshots`, no HTML diff report and no trace viewer. Those are what make visual regression workable.
2. **For agents clicking through by hand, use `playwright-cli`.** Microsoft now recommends it over the Playwright MCP for coding agents because it uses fewer tokens. Keep the MCP for exploratory loops. Both can emulate `"iPhone 15"`.
3. **Write scenarios in Rust and expose them through a CLI subcommand, not a test-only HTTP endpoint.** `app scenario seed <name> --db <file>` writes a SQLite file. `app serve --db <file> --addr 127.0.0.1:0` serves it and prints the port. The same `Scenario` functions run inside `#[sqlx::test]` Rust tests. Seed each scenario once, then copy the file for each worker or test (`VACUUM INTO` or a plain file copy).
4. **Isolate runs by giving each one its own DB file, its own port and its own browser session.** In Playwright Test, use a worker-scoped fixture keyed on `parallelIndex`. For agents, use `PLAYWRIGHT_CLI_SESSION` or `--isolated`.
5. **Take visual baselines only inside the pinned `mcr.microsoft.com/playwright:v1.64.1-noble` image**, using WebKit with `devices['iPhone 15']`. On the Mac, run the browser in that container through `playwright run-server` while the tests and the Rust app run natively. Drop `{platform}` from `snapshotPathTemplate`. Self-host the app's font, freeze the server's clock and disable animations.
6. **PR screenshots: since gh 2.99 (2026-09-01), `gh pr create/edit/comment --attach file.png` uploads an image and embeds it inline.** That is the first-party answer when an agent opens the PR locally with the user's `gh` login. It does **not** work with the Actions `GITHUB_TOKEN` (GitHub App installation tokens get a 404, [cli/cli#14309](https://github.com/cli/cli/issues/14309)). In CI, commit the PNGs to a `screenshots` branch and embed them with the documented `../blob/<sha>/path.png?raw=true` relative link. Use unzipped Actions artifacts (`archive: false`) only for linking, not inline display.
7. **One command:** `just check` runs fmt, clippy, the sqlx offline check, `cargo test`, then the Playwright suite headless in the pinned container.

---

## 1. Driving the browser: Node Playwright vs Rust bindings vs MCP/CLI

### Node Playwright Test (`@playwright/test`)

What you get that matters here:

- **Device projects.** Spread `devices['iPhone 13']` (or any other) into a project's `use` block. The descriptor sets viewport, user agent, `isMobile` and `hasTouch` ([Emulation](https://playwright.dev/docs/emulation)). The current descriptor list includes `iPhone 15` through `iPhone 17 Pro Max`. `iPhone 15` is viewport 393×659, `deviceScaleFactor: 3`, `isMobile`, `hasTouch`, `defaultBrowserType: 'webkit'` ([deviceDescriptorsSource.json](https://github.com/microsoft/playwright/blob/main/packages/isomorphic/deviceDescriptorsSource.json)).
- **`toHaveScreenshot`.** It stores baselines next to the test and compares later runs against them. When no baseline exists, it captures until two screenshots in a row match. Update baselines with `--update-snapshots` ([Visual comparisons](https://playwright.dev/docs/test-snapshots)), which takes `all`, `changed`, `missing` or `none` ([CLI](https://playwright.dev/docs/test-cli)).
- **`webServer`** starts the app before the tests run, with options such as `command`, `url`, `reuseExistingServer`, `env`, a `wait` regex on stdout, and `gracefulShutdown` ([Web server](https://playwright.dev/docs/test-webserver)).
- **Workers, fixtures, sharding** ([Parallelism](https://playwright.dev/docs/test-parallel), [Fixtures](https://playwright.dev/docs/test-fixtures)), the HTML report, and the official Docker image ([Docker](https://playwright.dev/docs/docker)).
- **Test Agents** (planner, generator, healer) set up with `npx playwright init-agents --loop=claude`. They write TypeScript specs ([Test Agents](https://playwright.dev/docs/test-agents)).

Cost: a `package.json` and Node in the repo and in CI.

### Rust bindings

| Crate | State (crates.io, 2026-12-05) | Verdict |
|---|---|---|
| [`playwright-rs`](https://crates.io/crates/playwright-rs) (padamson/playwright-rust) | 0.21.1, released 2026-11-19, about 313k downloads. Pre-1.0: "API stabilizing" | Viable, but no test runner |
| [`playwright`](https://crates.io/crates/playwright) (octaltree) | 0.0.20, last release 2022-08 | Abandoned |
| `chromiumoxide`, `fantoccini`, `thirtyfour`, `headless_chrome` | Active | CDP or WebDriver only. No device descriptors and no screenshot comparison built in |

Facts about `playwright-rs`, from its [README](https://github.com/padamson/playwright-rust):

- It is "a thin JSON-RPC client to the same server playwright-python, playwright-java and playwright-dotnet use". It claims "Full Python API parity" and tests Chromium, Firefox and WebKit in CI on Linux, macOS and Windows.
- It still runs the Node driver, but "The driver ships its own Node.js runtime, so no setup-node step is needed." The driver (about 130 MB) is assembled by the build script on first compile.
- Visual diffs come from an opt-in `screenshot-diff` feature that adds `expect(locator).to_have_screenshot(path, opts)` with `mask`, `animations`, `max_diff_pixels` and `threshold` ([example](https://github.com/padamson/playwright-rust/blob/main/crates/playwright/examples/visual_regression.rs)). It is a reimplementation inside the crate, and the caller manages baseline paths. There is no update-snapshots flag, no project matrix, no HTML diff viewer and no trace UI.
- `Browser::bind()` can expose a browser launched from Rust to `@playwright/mcp` or the Playwright CLI.

**Recommendation:** use Node Playwright Test for the browser layer. The test runner features (projects, snapshot management, the report, retries, Docker server mode) are the hard part, and only Node has them. Node is needed either way: `playwright-rs` ships its own. Keep the TypeScript small: specs call into Rust-owned scenarios (section 2) and assert on the page. Look at `playwright-rs` again if a Rust integration test ever needs a real browser.

### Agents checking their own work: `playwright-cli` vs Playwright MCP

The Playwright MCP README now says: "If you are using a **coding agent**, you might benefit from using the CLI+SKILLS instead", because CLI invocations "avoid loading large tool schemas and verbose accessibility trees into the model context". MCP "remains relevant for specialized agentic loops", such as exploratory or self-healing work ([playwright-mcp README](https://github.com/microsoft/playwright-mcp)).

[`@playwright/cli`](https://github.com/microsoft/playwright-cli):

- Install with `npm install -g @playwright/cli@latest`, then run `playwright-cli install --skills` to write `.claude/skills`.
- It is headless by default. Pass `--headed` to watch.
- Commands include `open --device="iPhone 15"`, `snapshot`, `click`, `type`, `screenshot --filename=f [--full-page] [--hires]`, `state-save` and `state-load`.
- Named sessions keep agents apart: `-s=<name>` or `PLAYWRIGHT_CLI_SESSION=<name>`.

[`@playwright/mcp`](https://github.com/microsoft/playwright-mcp) flags that matter here:

- `--device "iPhone 15"` and `--headless`.
- `--isolated`: an in-memory profile. The README warns that a persistent profile "can only be used by one browser instance at a time, so concurrent MCP clients sharing the same workspace will conflict".
- `--storage-state <path>` for logging in.

**Recommendation:** document `playwright-cli` in AGENTS.md as the way agents click through. The loop is: seed a scenario, serve it, `open --device="iPhone 15"`, then interact and take screenshots. Keep the MCP as an option for exploratory sessions. Write down one login helper: either a scenario that has a known user and password, or a saved `state-save` file for each scenario.

## 2. Seeding SQLite to a named scenario

Three options:

| | Test-only HTTP endpoint | CLI subcommand | Fixture files (`.sql` / `.sqlite`) |
|---|---|---|---|
| Same code for Rust tests and the browser | Yes, if it calls Rust scenario fns | Yes | `.sql` works with `#[sqlx::test(fixtures(...))]`, but it is raw SQL, not domain code |
| Risk | Must never be in a production build. Needs a cargo feature gate | None at runtime | None |
| Reset between tests without restarting the server | Yes | Restart the server or point it at a new file | Same as CLI |
| Drifts from the schema | No (goes through migrations and domain code) | No | Yes: SQL dumps rot as migrations change |
| Agent ergonomics | `curl -X POST` | One shell command | Copy a file |

**Recommendation: Rust scenario builder plus CLI. No HTTP endpoint at first.**

- Write scenarios as plain Rust: `pub async fn seed(pool: &SqlitePool, s: Scenario)`, with `Scenario` an enum such as `EmptyNewUser`, `MidProgramWithHistory` or `TopSetPr`. Build them on the domain's own write paths. A pure-SQL insert skips the invariants.
- **Rust tests.** `#[sqlx::test]` gives each test a fresh database with migrations applied, under `target/sqlx/test-dbs/…`. It cleans up after passing tests and keeps failed tests' databases "to facilitate debugging" ([sqlx::test](https://docs.rs/sqlx/latest/sqlx/attr.test.html)). Call `seed(&pool, Scenario::X)` at the start of the test. Use `fixtures(...)` only for tiny raw-SQL cases.
- **Browser and agents.** Add a subcommand to the app binary: `app scenario seed <name> --db <path>` runs migrations and then `seed`. A second, `app scenario list`, prints the names and one-line descriptions so agents can find them.
- **Speed.** Seed each scenario once per run into a template file. `VACUUM INTO 'copy.sqlite'` gives "a consistent snapshot" that is "minimal in size" ([SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html)). A plain file copy of a closed template also works. Copy the template for each worker or test instead of reseeding.
- **Time.** Scenarios hold relative history ("last Session 3 days ago"), and the server works out "last time / usual / best" from the current date. The app needs an injectable clock, for example `APP_NOW=2026-03-02T09:00:00Z`, accepted only in debug or `test-support` builds, so the server renders the same thing every run. Playwright's `page.clock` only overrides browser globals such as `Date` and `setTimeout` ([Clock](https://playwright.dev/docs/clock)). It cannot change server-rendered dates.
- Restarting the server for each test should be cheap, but measure it once the app exists. If it turns out to be too slow, add `POST /__test/scenario/{name}` behind `#[cfg(feature = "test-support")]`. Have the release build and the gate assert the feature is off.

## 3. Isolating parallel runs

Who runs in parallel: Playwright workers within one run, several agents on the same machine (they share this clone), and CI shards.

- **Port.** By default `topcoat::start` binds to `HOST`/`PORT`, falling back to `127.0.0.1:3000` ([topcoat::start](https://docs.rs/topcoat/latest/topcoat/fn.start.html)). For tests, bind your own listener on port 0 and pass it to `topcoat::serve_until(listener, service, signal)` ([serve_until](https://docs.rs/topcoat/latest/topcoat/fn.serve_until.html)). Print the real address (for example `LISTENING http://127.0.0.1:54123`) so callers never pick ports or collide.
- **DB file.** One file per server, in a temp dir.
- **Playwright Test.** Workers are separate OS processes. `parallelIndex` runs from 0 to `workers - 1` and survives a worker restart; `workerIndex` does not. The docs suggest isolating database data per worker ([Parallelism](https://playwright.dev/docs/test-parallel)). Use a worker-scoped fixture (`{ scope: 'worker' }`, see [Fixtures](https://playwright.dev/docs/test-fixtures)) that copies the template DB, spawns `app serve --db … --addr 127.0.0.1:0`, reads the printed URL and kills the server on teardown. `webServer` is set once in the config and launched before the tests run ([Web server](https://playwright.dev/docs/test-webserver)). It has no per-worker form, so it can't give each worker its own server. Use per-worker servers if tests write to the database. If every test starts from a fresh copy, a per-test fixture that restarts the server against a new copy is simplest and fully isolated.
- **Agents.** Each agent seeds into its own temp dir, serves on port 0, and uses its own browser session (`PLAYWRIGHT_CLI_SESSION=<agent-id>`, or MCP `--isolated`).
- **CI.** Playwright's CI guide recommends `workers: process.env.CI ? 1 : undefined` "to prioritize stability and reproducibility", with `--shard` to go wider ([CI](https://playwright.dev/docs/ci)). This suite will be small, so one worker in CI is fine. The fixture design still matters for local and agent runs.

## 4. Screenshots and visual regression at iPhone size

### Configuration

- A project `iphone` that uses `...devices['iPhone 15']`, which implies WebKit. Optionally a `desktop-chromium` project later.
- `expect.toHaveScreenshot` defaults that already help determinism: `animations: "disabled"`, `caret: "hide"`, `scale: "css"` ([PageAssertions](https://playwright.dev/docs/api/class-pageassertions#page-assertions-to-have-screenshot-1)). At `scale: "css"` an iPhone 15 baseline is 393 px wide, not 1179 px. That keeps files small and reduces anti-aliasing noise.
- `snapshotPathTemplate: '{testDir}/__screenshots__{/projectName}/{testFilePath}/{arg}{ext}'` ([TestConfig](https://playwright.dev/docs/api/class-testconfig#test-config-snapshot-path-template)). This drops `{platform}`, which is `process.platform`. The default names embed the platform because "Screenshots differ between browsers and platforms due to different rendering, fonts and more" ([Visual comparisons](https://playwright.dev/docs/test-snapshots)). Because baselines are only ever made in Linux (below), one set is enough, and macOS runs can't write stray `-darwin` baselines.
- Use `mask: [locator]` for anything left volatile, and `stylePath` for CSS that hides it ([Visual comparisons](https://playwright.dev/docs/test-snapshots)).
- Keep `threshold` at the default 0.2. Add a small `maxDiffPixels` only if real flakes appear.

### Keeping it from flaking

1. **One rendering environment.** Playwright: "Browser rendering can vary based on the host OS, version, settings, hardware… For consistent screenshots, run tests in the same environment where the baseline screenshots were generated" ([Visual comparisons](https://playwright.dev/docs/test-snapshots)). Use `mcr.microsoft.com/playwright:v1.64.1-noble`, pinned to the same version as `@playwright/test` ("Playwright will be unable to locate browser executables" if they differ), run with `--init --ipc=host` ([Docker](https://playwright.dev/docs/docker)). The image installs a fixed font set (`fonts-liberation`, `fonts-noto-color-emoji`, `fonts-freefont-ttf` and others, per [nativeDeps.ts](https://github.com/microsoft/playwright/blob/main/packages/playwright-core/src/server/registry/nativeDeps.ts)).
2. **On the Mac, use the browser in Docker and everything else natively.** The Docker docs describe running `npx -y playwright@1.64.1 run-server --port 3000 --host 0.0.0.0` in the container, then running tests on the host with `PW_TEST_CONNECT_WS_ENDPOINT=ws://127.0.0.1:3000/`. Pass `--add-host=hostmachine:host-gateway` so the browser can reach the app on the host at `hostmachine` ([Docker](https://playwright.dev/docs/docker)). The Rust app and the test runner stay native and fast, and pixels come from Linux WebKit, exactly as in CI. Baselines are only ever updated this way (`just screenshots-update`).
3. **Self-host the font.** The iPhone system font (`-apple-system`) does not exist in Linux, so a system font stack falls back to Liberation or FreeFont in the container. The baseline then shows neither what the phone shows nor anything stable across image upgrades. Bundle a web font with Topcoat's font support ([Topcoat README: Fonts](https://github.com/tokio-rs/topcoat#readme)) and wait for `document.fonts.ready` before taking screenshots.
4. **Freeze time and data.** Use the injectable server clock and fixed scenarios from section 2. Set `locale` and `timezoneId` in config ([Emulation](https://playwright.dev/docs/emulation)).
5. **Move the mouse away** before full-page shots, because hover states get captured (`page.mouse.move(-1, -1)`, see [Visual comparisons](https://playwright.dev/docs/test-snapshots)).
6. **Know what WebKit-in-Docker is.** Playwright's WebKit "is derived from the latest WebKit main branch sources" and is not branded Safari, and the "closest-to-Safari experience" is WebKit on macOS ([Browsers](https://playwright.dev/docs/browsers)). Treat the baselines as regression detectors, not as proof of how it looks on a real iPhone. Before release, check by hand on the phone.

## 5. Getting screenshots into PRs

### The real options (December 2026)

| Option | Renders inline in PR? | Private repo | Works from Actions `GITHUB_TOKEN`? | Notes |
|---|---|---|---|---|
| **`gh … --attach`** (gh ≥ 2.99) | Yes (`user-attachments` URL) | "only people with access to the repository can view the uploaded files" ([Attaching files](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files)) | **No.** Installation tokens get a 404. The maintainer called it "intended behavior for now" ([cli/cli#14309](https://github.com/cli/cli/issues/14309)). OAuth (`gh auth login`) and classic PATs work ([changelog](https://github.blog/changelog/2026-09-01-github-cli-media-in-issues-pull-requests-and-comments/)) | Needs write access. Images up to 10 MB. PNG, JPEG, GIF, WebP and SVG. Up to 50 files per command. Removing the link does not delete the file ([anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls)) |
| **Commit to a branch** and use a relative link | Yes | Yes. GitHub documents `../blob/main/path.png?raw=true` for "issues, pull requests and comments of the repository" ([Basic formatting: Images](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#images)) | Yes (`contents: write`) | Pin to a commit SHA, not a branch name. Grows the repo: use an orphan branch and prune it from time to time |
| **Actions artifact, `archive: false`** (upload-artifact v7) | No. It is a link, but the browser shows images directly ([changelog 2026-02-26](https://github.blog/changelog/2026-02-26-github-actions-now-supports-uploading-and-downloading-non-zipped-artifacts/)) | `artifact-url` works only for "logged-in" users ([upload-artifact](https://github.com/actions/upload-artifact)) | Yes | One file per artifact. Expires after at most 90 days. Good for the full Playwright HTML report |
| Release assets | Not verified from a primary source for private repos | Not verified | Yes | Not recommended: it turns releases into storage |
| Third-party (S3, imgur, `gh-image` with a session cookie) | Yes | Images are public, or the tool needs a browser session token | n/a | Not recommended for a private app |
| Issue artifacts (`gh issue artifact create --attach`) | Issues only, preview ([changelog 2026-10-28](https://github.blog/changelog/2026-10-28-issue-artifacts-are-now-in-public-preview/)) | n/a | n/a | Not for PRs |

### Recommendation

- **Agent-opened PRs (the main case).** The agent runs locally with Philip's `gh` OAuth login, so `--attach` works.
  - The PR skill writes `pr-body.md` with `![iPhone: Session log, after](e2e/__screenshots__/iphone/…/session-log.png)`.
  - It then runs `gh pr create --body-file pr-body.md --attach <each png>`.
  - `gh` rewrites the local paths into uploaded URLs and keeps the alt text ([Attaching files with GitHub CLI](https://docs.github.com/en/github-cli/github-cli/attaching-files-with-github-cli)).
  - On later pushes, `gh pr edit --body-file … --attach …` refreshes the body, or `gh pr comment --edit-last --create-if-none` keeps a single screenshot comment up to date.
- **Which screenshots.** List the baseline PNGs that changed: `git diff --name-only origin/main -- 'e2e/__screenshots__/**'`. Put each one next to its old version (`git show origin/main:<path> > before.png`) as before and after. A PR that changes UI without changing a baseline is a signal in itself: either there is no test covering that screen, or the change is invisible. For screens without a baseline, the agent attaches its own `playwright-cli screenshot` captures.
- **CI later (bot-opened PRs or a check that posts screenshots).** `GITHUB_TOKEN` can't `--attach`. Commit the PNGs to an orphan `screenshots` branch under `pr-<n>/<sha>/` and embed them with `../blob/<commit-sha>/pr-<n>/<sha>/x.png?raw=true`. Separately, upload the Playwright HTML report as an artifact. A classic PAT stored as a secret would also make `--attach` work, but it is a long-lived broad token. Revisit if cli/cli#14309 lands.

## 6. One command

`just check` (or `cargo xtask check`) runs:

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo sqlx prepare --check` (offline query metadata up to date)
4. `cargo test` (unit tests plus `#[sqlx::test]` integration tests using the scenarios)
5. `cargo build` of the app binary, then Playwright in the pinned container. Either the whole thing runs in `mcr.microsoft.com/playwright:v1.64.1-noble`, or on the Mac the container runs `run-server` and `npx playwright test` runs on the host with `PW_TEST_CONNECT_WS_ENDPOINT`. Headless is the default.

In CI, run the same `just check` inside `container: image: mcr.microsoft.com/playwright:v1.64.1-noble` (the form shown in [CI](https://playwright.dev/docs/ci)), with a Rust toolchain installed in the job. Upload `playwright-report/` with `if: ${{ !cancelled() }}`.

Companion commands: `just screenshots-update` (always through the container), `just scenario <name>` (seed and serve, printing the URL for an agent), `just e2e --ui` for local debugging.

## Open questions for #13

- `just` or `cargo xtask` as the single entry point.
- Per-test or per-worker servers. Per-test is simplest if startup stays cheap; measure once the app exists.
- Which screens get baselines at first. Suggestion: one per primary screen at iPhone 15, plus the "what to aim for today" panel at its most complicated scenario.
- Whether scenarios carry a known login, or the tests log in through the UI once and reuse `storageState`.

## Sources

- Playwright: [Visual comparisons](https://playwright.dev/docs/test-snapshots), [PageAssertions.toHaveScreenshot](https://playwright.dev/docs/api/class-pageassertions#page-assertions-to-have-screenshot-1), [TestConfig.snapshotPathTemplate](https://playwright.dev/docs/api/class-testconfig#test-config-snapshot-path-template), [Emulation](https://playwright.dev/docs/emulation), [device descriptors](https://github.com/microsoft/playwright/blob/main/packages/isomorphic/deviceDescriptorsSource.json), [Docker](https://playwright.dev/docs/docker), [CI](https://playwright.dev/docs/ci), [Web server](https://playwright.dev/docs/test-webserver), [Parallelism](https://playwright.dev/docs/test-parallel), [Fixtures](https://playwright.dev/docs/test-fixtures), [CLI](https://playwright.dev/docs/test-cli), [Clock](https://playwright.dev/docs/clock), [Browsers](https://playwright.dev/docs/browsers), [Test Agents](https://playwright.dev/docs/test-agents), [nativeDeps.ts](https://github.com/microsoft/playwright/blob/main/packages/playwright-core/src/server/registry/nativeDeps.ts)
- [microsoft/playwright-mcp README](https://github.com/microsoft/playwright-mcp), [microsoft/playwright-cli README](https://github.com/microsoft/playwright-cli)
- Rust: [playwright-rs on crates.io](https://crates.io/crates/playwright-rs), [padamson/playwright-rust](https://github.com/padamson/playwright-rust), [octaltree/playwright-rust](https://github.com/octaltree/playwright-rust), [sqlx::test](https://docs.rs/sqlx/latest/sqlx/attr.test.html), [topcoat::start](https://docs.rs/topcoat/latest/topcoat/fn.start.html), [topcoat::serve_until](https://docs.rs/topcoat/latest/topcoat/fn.serve_until.html), [Topcoat README](https://github.com/tokio-rs/topcoat)
- [SQLite VACUUM INTO](https://www.sqlite.org/lang_vacuum.html)
- GitHub: [Attaching files](https://docs.github.com/en/get-started/writing-on-github/working-with-advanced-formatting/attaching-files), [Attaching files with GitHub CLI](https://docs.github.com/en/github-cli/github-cli/attaching-files-with-github-cli), [About anonymized URLs](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/about-anonymized-urls), [Basic formatting: Images](https://docs.github.com/en/get-started/writing-on-github/getting-started-with-writing-and-formatting-on-github/basic-writing-and-formatting-syntax#images), [Changelog: gh media attachments (2026-09-01)](https://github.blog/changelog/2026-09-01-github-cli-media-in-issues-pull-requests-and-comments/), [Changelog: non-zipped artifacts (2026-02-26)](https://github.blog/changelog/2026-02-26-github-actions-now-supports-uploading-and-downloading-non-zipped-artifacts/), [Changelog: issue artifacts (2026-10-28)](https://github.blog/changelog/2026-10-28-issue-artifacts-are-now-in-public-preview/), [actions/upload-artifact](https://github.com/actions/upload-artifact), [cli/cli#14309](https://github.com/cli/cli/issues/14309), [cli/cli attachments client](https://github.com/cli/cli/blob/trunk/internal/attachments/client.go)
