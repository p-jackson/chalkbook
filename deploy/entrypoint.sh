#!/bin/sh
# The production container's entrypoint (ADR 0007, docs/runbook.md):
#
# 1. If the volume has no database, restore it from the Tigris replica.
# 2. If there's still none, stop, loudly, unless CHALKBOOK_INIT_DB=1. That
#    happens only on the very first deploy: otherwise it means the volume is
#    empty and the restore found nothing, and starting an empty database would
#    hide that (a misconfigured bucket makes the restore silently do nothing).
# 3. Run `chalkbook serve` under `litestream replicate`, which replicates every
#    write and, on SIGTERM, stops chalkbook and syncs the last of the WAL.
#
# CHALKBOOK_MAINTENANCE=1 skips all of that and just idles, so the Machine stays
# up for `fly ssh console` even when chalkbook can't start (a failed migration)
# or the database must not be touched while it's swapped.
set -eu

db="${DATABASE_PATH:?DATABASE_PATH must be set}"

if [ "${CHALKBOOK_MAINTENANCE:-}" = "1" ]; then
  echo "entrypoint: CHALKBOOK_MAINTENANCE=1: not starting Litestream or chalkbook." >&2
  echo "entrypoint: work on $db over fly ssh console, then deploy without it." >&2
  trap 'exit 0' INT TERM
  while :; do
    sleep 3600 &
    wait $!
  done
fi

litestream restore -if-db-not-exists -if-replica-exists "$db"

if [ ! -f "$db" ]; then
  if [ "${CHALKBOOK_INIT_DB:-}" = "1" ]; then
    echo "entrypoint: no database at $db and nothing in the replica." >&2
    echo "entrypoint: CHALKBOOK_INIT_DB=1, so chalkbook will create an empty one." >&2
  else
    cat >&2 <<MESSAGE
entrypoint: FATAL: there is no database at $db, and restoring from the
entrypoint: replica found nothing. Refusing to start with an empty database.
entrypoint: - If this is the very first deploy: fly deploy --ha=false --remote-only -e CHALKBOOK_INIT_DB=1
entrypoint: - Otherwise check the Tigris secrets (BUCKET_NAME, AWS_*) and the
entrypoint:   replica, and see "Lost volume" in docs/runbook.md.
MESSAGE
    exit 1
  fi
fi

exec litestream replicate -exec "chalkbook serve"
