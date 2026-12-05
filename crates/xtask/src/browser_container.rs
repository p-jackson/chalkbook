//! The pinned Playwright container the `visual` project's browser runs in
//! (ADR 0005). The browser draws text differently on a Mac and on Linux, so baselines
//! only ever come from this Linux image, on a Mac as in CI. The app and the test
//! runner stay native: the container runs `playwright run-server`, and the tests
//! connect to it, exposing the host's loopback so the browser can reach the app.

use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail, ensure};

/// How long the container may take to download Playwright and start listening.
const STARTUP: Duration = Duration::from_mins(3);

/// Fails with instructions when the Docker daemon can't be reached.
pub(crate) fn require_docker() -> anyhow::Result<()> {
    let running = Command::new("docker")
        .args(["info", "--format", "{{.ServerVersion}}"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    ensure!(
        running,
        "Docker isn't running. The `visual` Playwright tests run their browser in the \
         pinned Playwright container (ADR 0005), so `cargo xtask check` needs Docker.\n    \
         Start Docker Desktop (or the Docker daemon) and run this again.\n    \
         While iterating on something with no visual change, \
         `cargo xtask e2e --project functional` needs no Docker."
    );
    Ok(())
}

/// A running `playwright run-server` container. Dropping it removes the container.
pub(crate) struct BrowserContainer {
    id: String,
    /// The WebSocket the tests connect to.
    pub(crate) endpoint: String,
}

impl BrowserContainer {
    /// Starts the container whose Playwright version matches `@playwright/test`
    /// in `e2e/package.json`, and waits until it is listening.
    pub(crate) fn start(e2e_dir: &Path) -> anyhow::Result<Self> {
        let version = playwright_version(e2e_dir)?;
        let image = format!("mcr.microsoft.com/playwright:v{version}-noble");
        eprintln!("==> starting the visual tests' browser in {image}");
        let output = Command::new("docker")
            .args([
                "run",
                "--detach",
                "--rm",
                "--init",
                "--user",
                "pwuser",
                "--workdir",
                "/home/pwuser",
                "--publish",
                "127.0.0.1::3000",
                &image,
                "/bin/sh",
                "-c",
                &format!("npx -y playwright@{version} run-server --port 3000 --host 0.0.0.0"),
            ])
            .stderr(Stdio::inherit())
            .output()
            .context("couldn't run docker")?;
        ensure!(output.status.success(), "couldn't start {image}");
        let mut container = Self {
            id: String::from_utf8(output.stdout)?.trim().to_owned(),
            endpoint: String::new(),
        };

        let address = Self::docker(&["port", &container.id, "3000/tcp"])?;
        let address = address
            .lines()
            .next()
            .context("the container's port isn't published")?;
        container.endpoint = format!("ws://{address}/");
        container.wait_until_listening()?;
        Ok(container)
    }

    fn wait_until_listening(&self) -> anyhow::Result<()> {
        let started = Instant::now();
        loop {
            let logs = Self::docker(&["logs", &self.id])?;
            if logs.contains("Listening on") {
                return Ok(());
            }
            let running = Self::docker(&["inspect", "--format", "{{.State.Running}}", &self.id]);
            if !running.is_ok_and(|running| running.trim() == "true") {
                bail!("the browser container stopped before it was listening:\n{logs}");
            }
            if started.elapsed() > STARTUP {
                bail!("the browser container wasn't listening after {STARTUP:?}:\n{logs}");
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Runs a docker command and returns its stdout and stderr together.
    fn docker(args: &[&str]) -> anyhow::Result<String> {
        let output = Command::new("docker")
            .args(args)
            .output()
            .context("couldn't run docker")?;
        ensure!(
            output.status.success(),
            "docker {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        Ok(text)
    }
}

impl Drop for BrowserContainer {
    fn drop(&mut self) {
        // Best effort: `--rm` cleans up after the container stops, however it stops.
        let _removed = Command::new("docker")
            .args(["rm", "--force", &self.id])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// The exact `@playwright/test` version `e2e/package.json` pins. The container's
/// `run-server` must be the same version as the test runner.
fn playwright_version(e2e_dir: &Path) -> anyhow::Result<String> {
    let path = e2e_dir.join("package.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("couldn't read {}", path.display()))?;
    pinned_version(&text).with_context(|| format!("in {}", path.display()))
}

fn pinned_version(package_json: &str) -> anyhow::Result<String> {
    let package: serde_json::Value = serde_json::from_str(package_json)?;
    let version = package
        .pointer("/devDependencies/@playwright~1test")
        .and_then(serde_json::Value::as_str)
        .context("no @playwright/test in devDependencies")?;
    ensure!(
        !version.is_empty() && version.chars().all(|ch| ch.is_ascii_digit() || ch == '.'),
        "@playwright/test must be pinned to an exact version, to match the container's, not {version:?}"
    );
    Ok(version.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_pinned_playwright_version() {
        let json = r#"{"devDependencies": {"@playwright/test": "1.65.2", "eslint": "10.16.0"}}"#;
        assert_eq!(pinned_version(json).unwrap(), "1.65.2");
    }

    #[test]
    fn e2e_pins_an_exact_playwright_version() {
        let e2e = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../e2e");
        playwright_version(&e2e).unwrap();
    }

    #[test]
    fn a_version_range_is_rejected() {
        let json = r#"{"devDependencies": {"@playwright/test": "^1.65.2"}}"#;
        assert!(pinned_version(json).is_err());
    }

    #[test]
    fn a_missing_playwright_is_reported() {
        assert!(pinned_version(r#"{"devDependencies": {}}"#).is_err());
    }
}
