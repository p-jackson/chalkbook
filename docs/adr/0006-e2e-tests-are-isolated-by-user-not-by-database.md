# E2E tests are isolated by user, not by database

Most e2e tests start from a fixture instead of clicking their way to a state, and there will be hundreds of them. Each Playwright worker gets one SQLite file and one server for the whole run. Each test loads its fixture **under a freshly generated user** into that shared file (`web fixtures load <name> --db <worker.db> --user <random>`, run as a subprocess while the server keeps running in WAL mode) and logs in as that user. This works because every `db` function filters on the owner's `UserId`. A fresh DB per test would mean restarting or re-pointing the server each time. As a side effect, every e2e test also checks that user scoping holds.

## Considered Options

- **A fresh DB file and server per test:** rejected as too slow for the number of tests planned.
- **A test-only HTTP endpoint for seeding or resetting:** not needed while the CLI is fast enough. If it's ever added, it goes behind the `test-support` feature.

## Consequences

- No e2e test may assert on global state (counts across all users, "the only Session in the DB"). A test sees only its own user's data.
- Fixtures must accept a user name rather than hard-coding one, and must date everything relative to the fixed fixture "now".
