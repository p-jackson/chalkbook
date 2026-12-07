use std::{
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context as _, bail, ensure};

const STARTUP_TIMEOUT: Duration = Duration::from_mins(3);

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

pub(crate) struct BrowserContainer {
    id: String,
    pub(crate) endpoint: String,
}

impl BrowserContainer {
    pub(crate) fn start(e2e_dir: &Path) -> anyhow::Result<Self> {
        let version = playwright_version(e2e_dir)?;
        let image = image(&version);
        eprintln!("==> starting the pinned container's browser in {image}");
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
            if started.elapsed() > STARTUP_TIMEOUT {
                bail!("the browser container wasn't listening after {STARTUP_TIMEOUT:?}:\n{logs}");
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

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
        let _removed = Command::new("docker")
            .args(["rm", "--force", &self.id])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn image(version: &str) -> String {
    format!("mcr.microsoft.com/playwright:v{version}-noble")
}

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
    fn ci_pulls_the_image_the_tests_use() {
        let workflow =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
        let workflow = std::fs::read_to_string(workflow).unwrap();
        assert!(workflow.contains(&image("$version")));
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
