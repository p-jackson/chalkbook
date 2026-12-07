#![expect(
    clippy::print_stderr,
    reason = "a task runner reports progress on stderr"
)]

use std::{
    io::{BufRead as _, BufReader, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context as _, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};

mod browser_container;
mod comments;
mod git;
mod migrations;
mod pr_shots;

#[derive(Parser)]
#[command(name = "cargo xtask", about = "Chalkbook's task runner")]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    #[command(
        about = "The whole verification gate, every step in order. \"Done\" means this passed"
    )]
    Check {
        #[arg(
            long,
            help = "List the comments this branch adds instead of failing on them. Only a human passes this."
        )]
        allow_comments: bool,
        #[arg(
            long,
            help = "Run the functional tests' browser in the visual tests' container too, so \
                    WebKit needn't be installed. For CI (ADR 0005)"
        )]
        functional_in_container: bool,
    },
    #[command(about = "Iterate: rustfmt, new comments, clippy, and the e2e type check and eslint")]
    Lint,
    #[command(
        about = "Only the gate's new-comments step. CI runs it as its own workflow, which reruns \
                 when the `allow-comments` label changes"
    )]
    Comments {
        #[arg(
            long,
            help = "List the comments this branch adds instead of failing on them. Only a human passes this."
        )]
        allow_comments: bool,
    },
    #[command(about = "Iterate: the Rust tests (domain, db, web in-process, boundaries)")]
    Test,
    #[command(about = "Iterate: build chalkbook and run Playwright")]
    E2e {
        #[arg(long, help = "Run only this Playwright project")]
        project: Option<Project>,
        #[arg(
            long,
            help = "Regenerate `@visual` baselines. Review the changed PNGs in the PR"
        )]
        update_snapshots: bool,
        #[arg(last = true, help = "Passed on to `playwright test`, after `--`")]
        playwright_args: Vec<String>,
    },
    #[command(
        about = "Serve chalkbook (with `test-support`) on a free port over a fresh database in \
                 `target/dev/`, with the clock frozen like the e2e tests'. For clicking through \
                 by hand or with the Playwright MCP. Prints the URL, an unused invite code and \
                 its sign-up link as JSON on stdout once it's listening; the server's log and \
                 the sign-up link go to stderr"
    )]
    Dev {
        #[arg(
            long,
            help = "Load this named fixture first (`chalkbook fixtures list`), and print its \
                    user's email and password and its handle with the URL"
        )]
        fixture: Option<String>,
        #[arg(
            long,
            default_value = "dev",
            requires = "fixture",
            help = "The fixture's user, whose email is `<user>@example.test`"
        )]
        user: String,
    },
    #[command(
        about = "Bundle a built `chalkbook` binary's assets into `assets/` next to it, where it \
                 loads them from. The Dockerfile runs this on the release build"
    )]
    Bundle {
        #[arg(help = "The built binary")]
        binary: PathBuf,
    },
    #[command(
        about = "The `@visual` baselines changed since the merge-base with the PR's base branch, \
                 as before/after pairs in `target/pr-shots/`, with the Screenshots markdown and \
                 `gh --attach` arguments. Checks nothing"
    )]
    PrShots {
        #[arg(
            long,
            default_value = "main",
            help = "The branch the PR merges into: `main`, or the branch below it in a stack"
        )]
        base: String,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Project {
    Functional,
    Visual,
}

impl Project {
    fn name(self) -> &'static str {
        match self {
            Self::Functional => "functional",
            Self::Visual => "visual",
        }
    }
}

struct Step {
    name: &'static str,
    run: fn(&Workspace, Options) -> anyhow::Result<()>,
}

#[derive(Clone, Copy)]
struct Options {
    allow_comments: bool,
    functional_browser: FunctionalBrowser,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionalBrowser {
    Native,
    Container,
}

const CHECK: [Step; 9] = [
    Step {
        name: "rustfmt",
        run: |workspace, _| fmt(workspace),
    },
    Step {
        name: "new comments",
        run: |workspace, options| new_comments(workspace, options.allow_comments),
    },
    Step {
        name: "clippy",
        run: |workspace, _| clippy(workspace),
    },
    Step {
        name: "cargo deny",
        run: |workspace, _| deny(workspace),
    },
    Step {
        name: "production build",
        run: |workspace, _| production_build(workspace),
    },
    Step {
        name: "migrations and sqlx metadata",
        run: |workspace, _| sqlx_prepare_check(workspace),
    },
    Step {
        name: "Rust tests",
        run: |workspace, _| rust_tests(workspace),
    },
    Step {
        name: "e2e type check and eslint",
        run: |workspace, _| e2e_lint(workspace),
    },
    Step {
        name: "Playwright",
        run: |workspace, options| e2e(workspace, None, options.functional_browser, false, &[]),
    },
];

fn main() -> anyhow::Result<()> {
    let workspace = Workspace::locate()?;
    match Cli::parse().command {
        Task::Check {
            allow_comments,
            functional_in_container,
        } => {
            let options = Options {
                allow_comments,
                functional_browser: if functional_in_container {
                    FunctionalBrowser::Container
                } else {
                    FunctionalBrowser::Native
                },
            };
            browser_container::require_docker()?;
            for (index, step) in CHECK.iter().enumerate() {
                let number = index + 1;
                eprintln!("\n==> [{number}/{}] {}", CHECK.len(), step.name);
                (step.run)(&workspace, options)
                    .with_context(|| format!("step {number} ({}) failed", step.name))?;
            }
            eprintln!("\n==> cargo xtask check passed");
            Ok(())
        }
        Task::Lint => {
            fmt(&workspace)?;
            new_comments(&workspace, false)?;
            clippy(&workspace)?;
            e2e_lint(&workspace)
        }
        Task::Test => rust_tests(&workspace),
        Task::E2e {
            project,
            update_snapshots,
            playwright_args,
        } => e2e(
            &workspace,
            project,
            FunctionalBrowser::Native,
            update_snapshots,
            &playwright_args,
        ),
        Task::Dev { fixture, user } => dev(&workspace, fixture.as_deref(), &user),
        Task::Comments { allow_comments } => new_comments(&workspace, allow_comments),
        Task::Bundle { binary } => bundle_assets(&workspace, &binary),
        Task::PrShots { base } => pr_shots::run(&workspace.root, &workspace.target, &base),
    }
}

struct Workspace {
    root: PathBuf,
    target: PathBuf,
}

impl Workspace {
    fn locate() -> anyhow::Result<Self> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .context("xtask isn't at crates/xtask")?
            .to_path_buf();
        let target =
            std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
        Ok(Self { root, target })
    }

    fn e2e_dir(&self) -> PathBuf {
        self.root.join("e2e")
    }

    fn cargo(&self) -> Command {
        let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command.current_dir(&self.root);
        command
    }

    fn npx(&self) -> Command {
        let mut command = Command::new("npx");
        command.arg("--no-install").current_dir(self.e2e_dir());
        command
    }
}

fn run(command: &mut Command) -> anyhow::Result<()> {
    let description = format!("{command:?}");
    let status = command
        .status()
        .with_context(|| format!("couldn't run {description}"))?;
    ensure!(status.success(), "{description} failed ({status})");
    Ok(())
}

fn require_cargo_tool(
    workspace: &Workspace,
    subcommand: &str,
    install: &str,
) -> anyhow::Result<()> {
    let found = workspace
        .cargo()
        .args([subcommand, "--version"])
        .output()
        .is_ok_and(|output| output.status.success());
    ensure!(
        found,
        "`cargo {subcommand}` isn't installed. Install it with:\n    {install}"
    );
    Ok(())
}

fn fmt(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace.cargo().args(["fmt", "--all", "--check"]))
}

fn new_comments(workspace: &Workspace, allow: bool) -> anyhow::Result<()> {
    let base_branch = std::env::var("GITHUB_BASE_REF")
        .ok()
        .filter(|branch| !branch.is_empty());
    comments::check(&workspace.root, base_branch.as_deref(), allow)
}

fn clippy(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace.cargo().args([
        "clippy",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--",
        "-D",
        "warnings",
    ]))
}

fn deny(workspace: &Workspace) -> anyhow::Result<()> {
    require_cargo_tool(
        workspace,
        "deny",
        "cargo install --locked cargo-deny@0.22.3",
    )?;
    run(workspace.cargo().args(["deny", "check"]))
}

fn production_build(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace
        .cargo()
        .args(["check", "-p", "web", "--no-default-features"]))
}

fn sqlx_prepare_check(workspace: &Workspace) -> anyhow::Result<()> {
    migrations::check_unchanged_since_main(&workspace.root)?;

    require_cargo_tool(
        workspace,
        "sqlx",
        "cargo install --locked sqlx-cli@0.9.1 --no-default-features --features sqlite",
    )?;
    std::fs::create_dir_all(&workspace.target)?;
    let database_url = format!("sqlite:{}", workspace.target.join("check.db").display());
    run(workspace
        .cargo()
        .args([
            "sqlx",
            "database",
            "reset",
            "-y",
            "--source",
            "crates/db/migrations",
        ])
        .env("DATABASE_URL", &database_url))?;
    run(workspace
        .cargo()
        .args([
            "sqlx",
            "prepare",
            "--workspace",
            "--check",
            "--",
            "--all-targets",
            "--all-features",
        ])
        .env("DATABASE_URL", &database_url)
        .env("SQLX_OFFLINE", "false"))
    .context(
        "`.sqlx/` is out of date: run `cargo xtask check` again after\n    \
         DATABASE_URL=sqlite:target/check.db cargo sqlx prepare --workspace -- --all-targets --all-features",
    )
}

fn rust_tests(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace
        .cargo()
        .args(["test", "--workspace", "--all-features"]))?;
    app_tests_built_as_production(workspace)
}

fn app_tests_built_as_production(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace.cargo().args([
        "test",
        "-p",
        "web",
        "--no-default-features",
        "--test",
        "app",
    ]))
}

fn e2e_lint(workspace: &Workspace) -> anyhow::Result<()> {
    npm_install(workspace)?;
    run(workspace.npx().args(["tsc", "--noEmit"]))?;
    run(workspace.npx().args(["eslint", "--max-warnings", "0", "."]))
}

fn e2e(
    workspace: &Workspace,
    project: Option<Project>,
    functional_browser: FunctionalBrowser,
    update_snapshots: bool,
    playwright_args: &[String],
) -> anyhow::Result<()> {
    let visual = !matches!(project, Some(Project::Functional));
    if visual {
        browser_container::require_docker()?;
    }
    npm_install(workspace)?;
    let chalkbook = build_chalkbook(workspace)?;
    if functional_browser == FunctionalBrowser::Native {
        run(workspace.npx().args(["playwright", "install", "webkit"]))?;
    }
    let container_kept_until_playwright_exits = if visual {
        Some(browser_container::BrowserContainer::start(
            &workspace.e2e_dir(),
        )?)
    } else {
        None
    };

    let mut command = workspace.npx();
    command
        .args(["playwright", "test"])
        .env("CHALKBOOK_BIN", &chalkbook);
    if let Some(container) = &container_kept_until_playwright_exits {
        command.env("CHALKBOOK_VISUAL_WS_ENDPOINT", &container.endpoint);
        if functional_browser == FunctionalBrowser::Container {
            command.env("CHALKBOOK_FUNCTIONAL_WS_ENDPOINT", &container.endpoint);
        }
    }
    if let Some(project) = project {
        command.args(["--project", project.name()]);
    }
    if update_snapshots {
        command.arg("--update-snapshots");
    }
    command.args(playwright_args);
    run(&mut command)
}

fn npm_install(workspace: &Workspace) -> anyhow::Result<()> {
    let e2e = workspace.e2e_dir();
    let modified = |path: PathBuf| {
        std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
    };
    let lock = modified(e2e.join("package-lock.json"));
    let installed = modified(e2e.join("node_modules/.package-lock.json"));
    let up_to_date =
        matches!((lock, installed), (Some(lock), Some(installed)) if installed >= lock);
    if up_to_date {
        return Ok(());
    }
    run(Command::new("npm").arg("ci").current_dir(e2e))
}

const FROZEN_NOW: &str = "1767603600000";

fn dev(workspace: &Workspace, fixture: Option<&str>, user: &str) -> anyhow::Result<()> {
    let chalkbook = build_chalkbook(workspace)?;
    let dir = workspace.target.join("dev");
    std::fs::create_dir_all(&dir)?;
    let database = dir.join(format!("{}.db", random_name()));

    let handle = match fixture {
        Some(name) => Some(fixtures_json(
            &chalkbook,
            &["load", name, "--user", user],
            &database,
        )?),
        None => None,
    };
    let invite = fixtures_json(&chalkbook, &["invite"], &database)?;
    let invite_field = |field: &str| {
        invite
            .get(field)
            .and_then(serde_json::Value::as_str)
            .with_context(|| format!("no `{field}` from `chalkbook fixtures invite`"))
    };
    let code = invite_field("invite")?;
    let signup_path = invite_field("signup")?;

    eprintln!(
        "==> serving {} with the clock frozen at {FROZEN_NOW}. Ctrl-C stops it.",
        database.display()
    );
    let mut server = Command::new(chalkbook)
        .args([
            "serve",
            "--port",
            "0",
            "--frozen-clock",
            FROZEN_NOW,
            "--init-db",
        ])
        .env("DATABASE_PATH", &database)
        .env("NO_COLOR", "1")
        .stdout(Stdio::piped())
        .spawn()
        .context("couldn't start `chalkbook serve`")?;
    let log = server
        .stdout
        .take()
        .context("no stdout from `chalkbook serve`")?;

    let mut announced = false;
    for line in BufReader::new(log).lines() {
        let line = line?;
        eprintln!("{line}");
        if !announced && let Some(url) = listening_url(&line) {
            announced = true;
            let user = |field: &str| handle.as_ref()?.pointer(&format!("/user/{field}")).cloned();
            let signup = format!("{url}{signup_path}");
            eprintln!("==> sign up at {signup}");
            let summary = serde_json::json!({
                "url": url,
                "invite": code,
                "signup": signup,
                "database": database,
                "email": user("email"),
                "password": user("password"),
                "handle": handle,
            });
            let mut stdout = std::io::stdout().lock();
            writeln!(stdout, "{summary}")?;
            stdout.flush()?;
        }
    }
    let status = server.wait()?;
    ensure!(status.success(), "`chalkbook serve` exited with {status}");
    Ok(())
}

fn fixtures_json(
    chalkbook: &Path,
    args: &[&str],
    database: &Path,
) -> anyhow::Result<serde_json::Value> {
    let name = format!("`chalkbook fixtures {}`", args.join(" "));
    let output = Command::new(chalkbook)
        .arg("fixtures")
        .args(args)
        .arg("--db")
        .arg(database)
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("couldn't run {name}"))?;
    ensure!(output.status.success(), "{name} failed");
    serde_json::from_slice(&output.stdout).with_context(|| format!("{name} didn't print JSON"))
}

fn listening_url(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("listening on ")?;
    rest.split_whitespace()
        .next()
        .filter(|url| url.starts_with("http://"))
}

fn random_name() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    format!("{:016x}", RandomState::new().hash_one(std::process::id()))
}

fn build_chalkbook(workspace: &Workspace) -> anyhow::Result<PathBuf> {
    run(workspace.cargo().args([
        "build",
        "-p",
        "web",
        "--bin",
        "chalkbook",
        "--features",
        "test-support",
    ]))?;
    let binary = workspace
        .target
        .join("debug")
        .join(format!("chalkbook{}", std::env::consts::EXE_SUFFIX));
    bundle_assets(workspace, &binary)?;
    Ok(binary)
}

fn bundle_assets(workspace: &Workspace, binary: &Path) -> anyhow::Result<()> {
    let bytes =
        std::fs::read(binary).with_context(|| format!("couldn't read {}", binary.display()))?;
    let out = binary
        .parent()
        .context("the binary has no parent directory")?
        .join("assets");
    let config = topcoat_asset::BundlerConfig::new()
        .cache_dir(workspace.target.join("topcoat/cache/assets"));
    if let Err(error) = topcoat_asset::Bundler::new(&config).bundle(&bytes, out) {
        bail!("couldn't bundle chalkbook's assets: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frozen_now_is_2026_01_05_at_0900_utc_the_same_as_the_e2e_servers() {
        assert_eq!(FROZEN_NOW, "1767603600000");
        let root = Workspace::locate().unwrap().root;
        let e2e_fixtures = std::fs::read_to_string(root.join("e2e/fixtures.ts")).unwrap();
        let e2e_now = e2e_fixtures
            .lines()
            .find_map(|line| line.strip_prefix("export const FROZEN_NOW = "))
            .unwrap()
            .trim_end_matches(';')
            .replace('_', "");
        assert_eq!(e2e_now, FROZEN_NOW);
    }
}
