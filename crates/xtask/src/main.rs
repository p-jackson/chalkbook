//! Chalkbook's task runner.
//!
//! `cargo xtask check` is the single verification command: "done" means it
//! passed. Its steps run in order, the first failure stops the run, and none can
//! be skipped. `lint`, `test` and `e2e` run parts of it, for iterating only.

#![expect(
    clippy::print_stderr,
    reason = "a task runner reports progress on stderr"
)]

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};

mod migrations;

#[derive(Parser)]
#[command(name = "cargo xtask", about = "Chalkbook's task runner")]
struct Cli {
    #[command(subcommand)]
    command: Task,
}

#[derive(Subcommand)]
enum Task {
    /// The whole verification gate, every step in order. "Done" means this passed.
    Check,
    /// Iterate: rustfmt, clippy, and the e2e type check and eslint.
    Lint,
    /// Iterate: the Rust tests (domain, db, web in-process, boundaries).
    Test,
    /// Iterate: build chalkbook and run Playwright.
    E2e {
        /// Run only this Playwright project.
        #[arg(long)]
        project: Option<Project>,
        /// Regenerate `@visual` baselines. Review the changed PNGs in the PR.
        #[arg(long)]
        update_snapshots: bool,
        /// Passed on to `playwright test`, after `--`.
        #[arg(last = true)]
        playwright_args: Vec<String>,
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

/// One step of `cargo xtask check`.
struct Step {
    name: &'static str,
    run: fn(&Workspace) -> anyhow::Result<()>,
}

/// The gate, in order (Verification gate and testing strategy, #13).
const CHECK: [Step; 8] = [
    Step {
        name: "rustfmt",
        run: fmt,
    },
    Step {
        name: "clippy",
        run: clippy,
    },
    Step {
        name: "cargo deny",
        run: deny,
    },
    Step {
        name: "production build",
        run: production_build,
    },
    Step {
        name: "migrations and sqlx metadata",
        run: sqlx_prepare_check,
    },
    Step {
        name: "Rust tests",
        run: rust_tests,
    },
    Step {
        name: "e2e type check and eslint",
        run: e2e_lint,
    },
    Step {
        name: "Playwright",
        run: |workspace| e2e(workspace, None, false, &[]),
    },
];

fn main() -> anyhow::Result<()> {
    let workspace = Workspace::locate()?;
    match Cli::parse().command {
        Task::Check => {
            for (index, step) in CHECK.iter().enumerate() {
                let number = index + 1;
                eprintln!("\n==> [{number}/{}] {}", CHECK.len(), step.name);
                (step.run)(&workspace)
                    .with_context(|| format!("step {number} ({}) failed", step.name))?;
            }
            eprintln!("\n==> cargo xtask check passed");
            Ok(())
        }
        Task::Lint => {
            fmt(&workspace)?;
            clippy(&workspace)?;
            e2e_lint(&workspace)
        }
        Task::Test => rust_tests(&workspace),
        Task::E2e {
            project,
            update_snapshots,
            playwright_args,
        } => e2e(&workspace, project, update_snapshots, &playwright_args),
    }
}

/// Paths the tasks work with.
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

/// Runs `command`, failing if it can't start or exits unsuccessfully.
fn run(command: &mut Command) -> anyhow::Result<()> {
    let description = format!("{command:?}");
    let status = command
        .status()
        .with_context(|| format!("couldn't run {description}"))?;
    ensure!(status.success(), "{description} failed ({status})");
    Ok(())
}

/// Fails with the install command when a cargo subcommand is missing.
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

/// The production build (no `test-support`) compiles.
fn production_build(workspace: &Workspace) -> anyhow::Result<()> {
    run(workspace
        .cargo()
        .args(["check", "-p", "web", "--no-default-features"]))
}

/// No merged migration changed, and `.sqlx/` matches the queries, checked
/// against a scratch database built from the migrations.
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
        .args(["test", "--workspace", "--all-features"]))
}

fn e2e_lint(workspace: &Workspace) -> anyhow::Result<()> {
    npm_install(workspace)?;
    run(workspace.npx().args(["tsc", "--noEmit"]))?;
    run(workspace.npx().args(["eslint", "--max-warnings", "0", "."]))
}

fn e2e(
    workspace: &Workspace,
    project: Option<Project>,
    update_snapshots: bool,
    playwright_args: &[String],
) -> anyhow::Result<()> {
    npm_install(workspace)?;
    let chalkbook = build_chalkbook(workspace)?;
    run(workspace.npx().args(["playwright", "install", "webkit"]))?;

    let mut command = workspace.npx();
    command
        .args(["playwright", "test"])
        .env("CHALKBOOK_BIN", &chalkbook);
    if let Some(project) = project {
        command.args(["--project", project.name()]);
        // The visual project has no tests until the first @visual one.
        if matches!(project, Project::Visual) {
            command.arg("--pass-with-no-tests");
        }
    }
    if update_snapshots {
        command.arg("--update-snapshots");
    }
    command.args(playwright_args);
    run(&mut command)
}

/// Installs e2e's npm packages when `package-lock.json` changed since the last install.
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

/// Builds the `chalkbook` binary Playwright runs and bundles its assets next to it.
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
    let profile_dir = workspace.target.join("debug");
    let binary = profile_dir.join(format!("chalkbook{}", std::env::consts::EXE_SUFFIX));
    let bytes =
        std::fs::read(&binary).with_context(|| format!("couldn't read {}", binary.display()))?;
    let config = topcoat_asset::BundlerConfig::new()
        .cache_dir(workspace.target.join("topcoat/cache/assets"));
    if let Err(error) =
        topcoat_asset::Bundler::new(&config).bundle(&bytes, profile_dir.join("assets"))
    {
        bail!("couldn't bundle chalkbook's assets: {error}");
    }
    Ok(binary)
}
