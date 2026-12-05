# One suspended Fly Machine, SQLite on its volume, Litestream to Tigris

Chalkbook runs as exactly one fly.io Machine in `syd`, with its SQLite database on that Machine's volume. The Machine suspends when idle and resumes when a request arrives. Litestream runs in the same container and replicates continuously to a Tigris bucket. On boot, if the volume has no database, Litestream restores it from that bucket. There is no managed database, no second instance and no staging app. The app serves essentially one person a few hours a week. Correctness matters more than scale. A single SQLite file is the simplest store to make correct, and a suspended Machine costs almost nothing while it sleeps.

## Considered Options

- **Managed Postgres, or SQLite with LiteFS:** rejected. Postgres adds a second service and a network hop for no benefit at this size. LiteFS is pre-1.0, Fly doesn't support it, and it hasn't had a release since April 2025.
- **An always-on Machine:** rejected. With one user it would be idle almost all the time, and an idle running Machine costs as much as a busy one. To keep wakes from being felt, the page sends `/wake` when the tab becomes visible, and resuming takes a few hundred milliseconds.
- **Fly volume snapshots as the only backup:** rejected, because they lose up to a day of data. They stay on (30-day retention) as an independent second copy.

## Consequences

- **Never scale past one Machine.** `fly scale count 2` or an HA deploy gives the new Machine an empty volume, and the two diverge.
- **Every deploy has a few seconds of downtime.** Fly doesn't allow blue-green or canary deploys for Machines with volumes.
- **Migrations run at app startup.** Fly's `release_command` runs without the volume attached, so it can't see the database.
- **A misconfigured bucket makes the restore silently do nothing.** So production never creates a database itself. The entrypoint refuses to boot without one, unless `CHALKBOOK_INIT_DB=1` is set for the very first deploy.
- **A weekly restore drill in GitHub Actions checks the backup.** It restores from Tigris with a read-only key and checks the result.
- **Admin commands over `fly ssh` need the Machine awake.** Start it with `fly machine start`, or open the site first.
- **In-memory state, such as login rate limits, resets after a full stop.** It survives a suspend.
