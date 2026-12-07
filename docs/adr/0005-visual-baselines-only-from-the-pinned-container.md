# Visual baselines come only from the pinned Playwright container

Screenshot comparisons (`toHaveScreenshot`) run in the pinned `mcr.microsoft.com/playwright` Linux image, with a frozen clock and frozen data, a self-hosted font, animations off and zero pixel tolerance. WebKit draws text and anti-aliasing differently on macOS and Linux, so a baseline made on a Mac would fail in CI, and the other way round. Only tests tagged `@visual` need this. They run in a separate Playwright project whose browser runs in the container via `run-server`, while the app and the test runner stay native. Every other e2e test runs headless WebKit at iPhone 15, native by default, and needs no Docker. `cargo xtask check` runs both projects, so the full gate needs Docker, but `cargo xtask e2e --project functional` doesn't.

CI is the exception: it passes `cargo xtask check --functional-in-container`, so the functional tests use the container's browser too. CI has to pull the image for the visual tests anyway, and installing a second WebKit with its system packages took over half a minute of every run.

## Considered Options

- **Run everything natively:** rejected. Baselines would differ between platforms.
- **Run every test in the container, everywhere:** rejected. Locally, it makes functional tests needlessly depend on Docker.
- **Compare baselines only in CI:** rejected. Agents couldn't check a visual change before pushing.

## Consequences

- Screenshots are opt-in. A test asks for one only when a layout is new or worth guarding (a new screen, the set sheet, a chart), and every `ui` playground example gets one. Most tests never take one.
- Screenshots taken by hand (by agents through the Playwright MCP, or with `cargo xtask dev`) are for looking at, never baselines.
