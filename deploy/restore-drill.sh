#!/bin/sh
# The restore drill (ADR 0007): restores the latest backup from Tigris into a
# temporary file and checks it's a usable, current Chalkbook database. Run
# weekly by .github/workflows/restore-drill.yml with a read-only Tigris key;
# also runnable by hand from the repo root with the same environment.
#
# Needs litestream and sqlite3 on PATH, and the variables deploy/litestream.yml
# reads: BUCKET_NAME, AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY,
# AWS_ENDPOINT_URL_S3, AWS_REGION. Logs only counts and dates, never rows.
# LITESTREAM_CONFIG overrides the config, e.g. to rehearse against a local replica.
set -eu

export LITESTREAM_CONFIG="${LITESTREAM_CONFIG:-deploy/litestream.yml}"

# The production path, so Litestream finds the replica in the config. Nothing
# is written there: the restore goes to -o.
export DATABASE_PATH=/data/chalkbook.db

fail() {
  echo "restore drill: FAILED: $*" >&2
  exit 1
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
restored="$tmp/restored.db"

# No -if-replica-exists: an empty or unreachable replica must fail the drill.
litestream restore -integrity-check full \
  -o "$restored" "$DATABASE_PATH"
[ -s "$restored" ] || fail "the restore produced no database"

query() {
  sqlite3 -readonly -batch -noheader "$restored" "$1"
}

integrity="$(query 'PRAGMA integrity_check')"
[ "$integrity" = "ok" ] || fail "PRAGMA integrity_check didn't pass"
echo "integrity_check: ok"

# Migration files are named <version>_<name>.sql, and versions sort by time.
newest_file="$(find crates/db/migrations -name '*.sql' -exec basename {} \; | sort | tail -n 1)"
[ -n "$newest_file" ] || fail "no migrations in crates/db/migrations"
newest="${newest_file%%_*}"
applied="$(query 'SELECT max(version) FROM _sqlx_migrations WHERE success')"
echo "newest migration: $newest; latest applied in the backup: $applied"
[ "$applied" = "$newest" ] || fail "the backup's latest migration is $applied, but main's newest is $newest"

users="$(query 'SELECT count(*) FROM users')"
echo "users: $users"
[ "$users" -ge 1 ] || fail "the backup has no users"

newest_login="$(query "SELECT coalesce(strftime('%Y-%m-%dT%H:%M:%SZ', max(created_at) / 1000, 'unixepoch'), 'never') FROM logins")"
echo "newest login created: $newest_login"

# A backup that stopped replicating still restores cleanly, so check it holds
# recent training: someone logs a Session at least every two weeks. Deleted
# Sessions count, since they're still in the backup until the purge.
newest_session="$(query "SELECT coalesce(strftime('%Y-%m-%dT%H:%M:%SZ', max(created_at) / 1000, 'unixepoch'), 'never') FROM sessions")"
echo "newest session created: $newest_session"
recent_sessions="$(query "SELECT count(*) FROM sessions WHERE created_at >= (unixepoch('now') - 14 * 24 * 60 * 60) * 1000")"
[ "$recent_sessions" -ge 1 ] || fail "the newest Session in the backup is more than 14 days old ($newest_session)"

echo "restore drill: passed"
