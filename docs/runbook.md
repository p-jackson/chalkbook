# Runbook

Production is one Fly Machine, `chalkbook` in `syd`, serving `chalkbook.fly.dev`. Its SQLite database is `/data/chalkbook.db` on the `data` volume. Litestream replicates it continuously to the Tigris bucket `misty-leaf-9963`, and Fly snapshots the volume daily. Both are kept 30 days. The Machine suspends when idle. Why it's built this way: [ADR 0007](adr/0007-one-suspended-fly-machine-with-litestream-backups.md).

How it fits together:

- **Deploys.** Every push to `main` deploys once `cargo xtask check` passes. `.github/workflows/deploy.yml` runs when a `check` run on a push to `main` succeeds, and deploys that commit with `flyctl deploy --remote-only --ha=false`. Deploys queue one at a time and are never cancelled partway. A newer push cancels an older push's `check` run, so an older commit never deploys after a newer one. Each deploy has a few seconds of downtime.
- **Stopping.** On a deploy or a stop, Fly sends SIGTERM. Litestream passes it on to chalkbook, waits for in-flight requests to finish, then uploads the last of the WAL to Tigris. `kill_timeout = "30s"` in `fly.toml` gives it time to do that: Fly's default of 5s would cut it short.
- **Boot.** `deploy/entrypoint.sh` runs on every boot:
  1. If the volume has no database, it restores one from Tigris.
  2. If there's still none, it refuses to start unless `CHALKBOOK_INIT_DB=1`.
  3. It runs `chalkbook serve` under `litestream replicate`.
- **Migrations.** `chalkbook serve` runs them before it listens. When any are pending, it first copies the database to `/data/pre-migrate/<UTC time>.db` and keeps the newest 3 copies.
- **Litestream's config.** `deploy/litestream.yml` becomes `/etc/litestream.yml` in the image. The entrypoint's restore and `litestream replicate` read it there, and the drill passes it with `-config`. Litestream expands `${VAR}` from the environment: on Fly, these are the secrets `fly storage create` set, plus `DATABASE_PATH` from `fly.toml`. In the config:
  - `type: s3` is required: without it, Litestream assumes a local file replica.
  - `endpoint` and `region` are set explicitly because Litestream doesn't read `AWS_ENDPOINT_URL_S3` or `AWS_REGION` itself. It does read the credentials, `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`.
  - Snapshots are daily and kept 720h (30 days). The finer-grained files between them are kept as long as the snapshots they build on, so a point-in-time restore reaches back 30 days.
- **Restore drill.** `.github/workflows/restore-drill.yml` runs every Sunday at 19:23 UTC, which is Monday morning in New Zealand, and can be run by hand from the Actions tab. It restores the latest backup with a read-only key and checks it (`deploy/restore-drill.sh`). Its failure email is the only alert. The bucket name sits in the workflow in plain text: it isn't a secret, since the bucket is private and the drill's key can only read it.

Never run more than one Machine: no `fly scale count 2`, and always pass `--ha=false`. A second Machine gets its own empty volume, and the two copies diverge.

## Before anything else

**Wake the Machine.** `fly ssh console` can't reach a suspended Machine. Open the site, or start it:

```sh
fly machine list             # the Machine's ID and state
fly machine start <id>
```

**Check the console's environment.** The commands below need `DATABASE_PATH` and the Tigris secrets: `chalkbook` reads the first, and `litestream` uses both to find `/etc/litestream.yml`'s replica. Check with `printenv DATABASE_PATH BUCKET_NAME`. If they're empty, copy them from the running entrypoint or chalkbook process:

```sh
for p in /proc/[0-9]*; do case "$(tr '\0' ' ' < $p/cmdline 2>/dev/null)" in *"chalkbook serve"*|*entrypoint.sh*) export $(tr '\0' '\n' < $p/environ | grep -E '^(DATABASE_PATH|BUCKET_NAME|AWS_[A-Z_]+)='); break;; esac; done
```

**Maintenance mode.** It keeps the Machine up without starting Litestream or chalkbook. Use it when chalkbook can't start, or when the database file must not change under you:

```sh
fly machine update <id> --env CHALKBOOK_MAINTENANCE=1 --skip-health-checks --yes
# … work over fly ssh console …
fly machine update <id> --env CHALKBOOK_MAINTENANCE=0 --yes
```

While it's on, the site is down and the health check fails. The entrypoint only acts on `1`, so `0` turns it off.

## Admin commands

The admin CLI runs on the Machine against the live database. It's in WAL mode, so the server can keep running. Wake the Machine first.

```sh
fly ssh console -C "chalkbook invite create --count 1"
```

The command prints each code with its `/signup?invite=CODE` path; put `https://chalkbook.fly.dev` in front.

To reset a forgotten password, or delete a user:

```sh
fly ssh console --pty -C "chalkbook user set-password someone@example.com"
fly ssh console -C "chalkbook user delete someone@example.com"
```

`set-password` asks for the new password twice without showing it, which needs the `--pty`, and logs the user out everywhere. If they were locked out by "Too many attempts", they still have to wait it out (15 minutes at most): the server holds that count in memory. `delete` removes the user and everything they own, and doesn't ask first. **Undo bad data** is the only way back.

To bring back a Session someone deleted by mistake, take its id from its `/sessions/<id>` URL:

```sh
fly ssh console -C "chalkbook session restore 42"
```

Deleted Sessions only hide, and `chalkbook serve` purges them for good 30 days after they were deleted, at startup and then daily. Restore refuses a Session that's unfinished while its user has started another: they have to finish or delete that one first. After the purge, **Undo bad data** is the only way back.

`sqlite3` is in the image too, for looking around: `fly ssh console -C "sqlite3 -readonly /data/chalkbook.db '.tables'"`.

## First deploy

This is done once, by hand. After it, CI deploys.

1. Deploy with permission to create the database:

   ```sh
   fly deploy --ha=false --remote-only -e CHALKBOOK_INIT_DB=1
   ```

   `--remote-only` builds on Fly's builder, as CI does, so the image is built for the Machine's amd64 even from a Mac. Every manual `fly deploy` here uses it, except when it deploys an existing image with `--image`.

   In the logs (`fly logs`) you should see:
   - Litestream's `no matching backups found`
   - `CHALKBOOK_INIT_DB=1, so chalkbook will create an empty one`
   - `listening on http://0.0.0.0:8080`

2. Make sure the flag isn't still set:

   ```sh
   fly ssh console -C "printenv CHALKBOOK_INIT_DB"
   ```

   If that prints `1`, turn it off with `fly machine update <id> --env CHALKBOOK_INIT_DB=0 --yes`. Left on, a lost volume plus a broken bucket would boot an empty database.

3. Create an invite (see **Admin commands**) and sign up at `https://chalkbook.fly.dev`.

4. Wait a minute for Litestream to upload. Then run the restore drill by hand: Actions → **restore drill** → **Run workflow**. Check that it passes. GitHub only offers **Run workflow** once the workflow is on `main`.

## A deploy fails because a migration failed

**Symptoms.** The deploy fails its health check, or the Machine keeps restarting. `fly logs` shows `couldn't apply database migrations`. The site is down until a fix ships.

**What state the database is in.** sqlx runs each migration in a transaction, so a migration that fails usually leaves the database exactly as it was. The exception is a migration marked `-- no-transaction`: one that fails partway is recorded as failed, and every later boot stops with a "dirty" error. Either way, the copy taken just before is in `/data/pre-migrate/`.

**Roll back:**

1. Get the site back on the previous image:

   ```sh
   fly releases --image                                  # the last good release's image
   fly deploy --ha=false --image <previous image ref>
   ```

2. If that image also fails to start, the migration did change the database. Its logs then say a migration "was previously applied but is missing", or that the database is dirty. Put the pre-migrate copy back:
   1. Turn on maintenance mode (see **Before anything else**).
   2. Over `fly ssh console`:

      ```sh
      ls /data/pre-migrate/                        # newest last
      sqlite3 /data/pre-migrate/<newest>.db 'PRAGMA integrity_check'
      mkdir -p /data/replaced
      mv /data/chalkbook.db /data/chalkbook.db-wal /data/chalkbook.db-shm /data/replaced/
      cp /data/pre-migrate/<newest>.db /data/chalkbook.db
      ```

   3. Turn maintenance mode off. Anything written between the copy and the failure is lost; with one user, that's rarely anything.

3. Revert the change on `main`, so the next CI deploy doesn't bring the migration back. Fix it in a **new** migration, never by editing the old one.

## The volume is lost

Restore-on-boot does the work. Create a new, empty volume named `data`:

```sh
fly volumes create data --region syd --size 1 --snapshot-retention 30
```

Then destroy the Machine that was attached to the lost volume and deploy:

```sh
fly machine destroy <id> --force
fly deploy --ha=false --remote-only
```

On boot, the logs show the restore from Tigris and then `listening`. Check that your data is there.

Don't set `CHALKBOOK_INIT_DB`: if the restore finds nothing, the boot should fail. If it does fail, the bucket or its secrets are the problem: `fly secrets list` should show `BUCKET_NAME` and the `AWS_*` secrets. Fall back to **Restore from a Fly volume snapshot**.

## Undo bad data: point-in-time restore

Use this when a bug or a mistake wrote bad data. Litestream can restore the database as it was at any moment in the last 30 days, at about 30-second resolution.

1. Pick a time just before the bad write, in UTC and RFC 3339, e.g. `2026-12-06T08:26:05Z`. `fly logs` helps.
2. Turn on maintenance mode, so nothing writes while you swap.
3. Over `fly ssh console`, restore that moment beside the live file and look at it:

   ```sh
   litestream restore -timestamp 2026-12-06T08:26:05Z -integrity-check full \
     -o /data/restored.db /data/chalkbook.db
   sqlite3 -readonly /data/restored.db 'SELECT count(*) FROM users'   # and whatever shows the bad data is gone
   ```

   `litestream ltx -level all /data/chalkbook.db` lists what the replica holds, if you need to see how far back it goes.

4. Swap it in:

   ```sh
   mkdir -p /data/replaced
   mv /data/chalkbook.db /data/chalkbook.db-wal /data/chalkbook.db-shm /data/replaced/
   mv /data/restored.db /data/chalkbook.db
   ```

5. Turn maintenance mode off. Litestream carries on from the restored database. A later restore from Tigris returns the restored data plus anything written after it, not the bad data. This was rehearsed against a local replica before this runbook was written.
6. Once you're sure, delete `/data/replaced/`.

## Restore from a Fly volume snapshot

This is the second copy, for when Tigris is unusable: the bucket is gone, or the replica is damaged. Snapshots are daily, so up to a day of data can be lost.

1. List the snapshots and make a volume from the one you want:

   ```sh
   fly volumes list                                 # the current volume's ID
   fly volumes snapshots list <volume id>
   fly volumes create data --region syd --size 1 --snapshot-retention 30 --snapshot-id <snapshot id>
   ```

2. Keep the old volume until you're done (`fly volumes snapshots create <old volume id>` takes one more copy). Then destroy the old Machine and the old volume, so the new volume is the only unattached `data` volume, and deploy:

   ```sh
   fly machine destroy <id> --force
   fly volumes destroy <old volume id>
   fly deploy --ha=false --remote-only
   ```

3. The database is on the volume, so the boot skips the restore and Litestream replicates it from there.
   - If the old bucket is gone, `fly storage create` makes a new one and sets new secrets.
   - Update `BUCKET_NAME` in `.github/workflows/restore-drill.yml`, and give the drill a new read-only key: the GitHub secrets `TIGRIS_RO_ACCESS_KEY_ID` and `TIGRIS_RO_SECRET_ACCESS_KEY`.
   - Run the drill by hand.

## The restore drill fails

The run's log says which check failed. It logs only counts and dates.

- **The restore failed, or found no backup.** Replication has stopped, or the read-only key has expired. Check `fly logs` for Litestream errors on the Machine.
- **`integrity_check` failed.** Restore an earlier point (**Undo bad data**) into a side file and find the last good one.
- **The latest migration doesn't match.** `main` has a migration that production hasn't applied. Either the last deploy failed (see the Actions tab), or replication stopped before it.
- **No users.** The bucket holds the wrong database. Check `BUCKET_NAME`.
- **The newest Session is more than 14 days old.** Replication may have stopped while the Machine kept serving, so the backup is stale: compare with the newest Session in the app, and check `fly logs` for Litestream errors. If nobody has logged a Session in two weeks, the backup is fine and the drill passes again after the next one.

To rehearse the drill without Tigris, run `deploy/restore-drill.sh` against a local `type: file` replica: point `LITESTREAM_CONFIG` at a config that names it.

## Development databases are disposable

Local, test and e2e databases are never migrated carefully or backed up. If sqlx reports a missing or changed migration locally, delete the database file and start again: `cargo xtask dev` makes a fresh one each time, and `chalkbook serve --init-db` creates one. Only production's database is precious, and no migration on `main` is ever edited (`cargo xtask check` enforces that).
