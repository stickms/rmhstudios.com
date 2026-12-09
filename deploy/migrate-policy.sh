#!/usr/bin/env bash
#
# Whether deploy.sh may skip `prisma migrate deploy` for this release, as
# functions deploy.sh sources (deploy/__tests__/migrate-policy.test.ts exercises them).
#
# WHY: the check starts a throwaway container from the 1.2 GB web image. On an idle host that
# takes 2-4 s; inside a deploy, while the pull is still extracting, 33-36 s (webhook.log) —
# about 50 s of the migrate stage. Most releases change no migration (4 of the 91 merges to
# main between 2026-12-05 and 2026-12-08 touched prisma/migrations), and then the check can
# only answer "up to date".
#
# The rule: skip only when the database's migration state is KNOWN to be the target's. That
# holds when the last release that reached the migrate stage succeeded, it is the release on
# record as last successful, and `git diff` finds nothing under prisma/migrations between its
# commit and the target. By induction each successful release leaves the database matching its
# own prisma/migrations: it either ran the check, or skipped it under this same rule. Anything
# else is doubt, and doubt runs the check as before:
#   - DEPLOY_FORCE_MIGRATE_CHECK=1;
#   - no successful release on record (a first deploy, a lost journal);
#   - a later release reached the migrate stage and did not succeed (it may have applied
#     migrations, a failed `migrate deploy` may have applied part of one, and a web rollback
#     after migrating leaves the newer schema behind);
#   - the last successful commit is not in this clone, or git diff fails;
#   - anything under prisma/migrations changed (migration_lock.toml included).
#
# The check also proved the database reachable before any service was restarted. When it is
# skipped, deploy.sh's pool-sizing step (scripts/db-connection-budget.mjs, which connects to the
# same DATABASE_URL during the pull, from the live web container or a throwaway one, and prints
# `db-budget: max_connections=` only if it did) is that proof, and when it does not print that,
# deploy.sh runs the full check after all, still before any service restarts.

# migrate_last_migrating_release <journal dir> <this release id>
# Prints "<id> <phase>" of the newest OTHER release that reached the migrate stage (its events
# include `migrate`), by the time of that event; nothing when there is none. Queued, superseded
# and skipped releases never reached it, so they do not count. Prints "unreadable <file>" for a
# record it cannot parse, which the caller treats as doubt.
migrate_last_migrating_release() {
    node -e '
const fs = require("fs"), path = require("path");
const [dir, self] = process.argv.slice(1);
let best = null;
let names = [];
try { names = fs.readdirSync(dir); } catch { process.exit(0); }
for (const name of names) {
  if (!/^release-[a-zA-Z0-9_-]+\.json$/.test(name)) continue;
  const id = name.slice(0, -5);
  if (id === self) continue;
  let state;
  try { state = JSON.parse(fs.readFileSync(path.join(dir, name), "utf8")); }
  catch { process.stdout.write(`unreadable ${name}`); process.exit(0); }
  for (const event of state.events || [])
    if (event.phase === "migrate" && (!best || event.at > best.at)) best = { id, at: event.at, phase: state.phase };
}
if (best) process.stdout.write(`${best.id} ${best.phase}`);
' "$1" "$2"
}

# migrate_check_skippable <force: 1|0> <last successful sha> <last successful id> <"id phase" from migrate_last_migrating_release> <target sha>
# Returns 0 when the check may be skipped, 1 when it must run; MIGRATE_POLICY_REASON says why
# either way. Uses GIT_BIN (default git) in the current directory.
migrate_check_skippable() {
    local force=$1 last_sha=$2 last_id=$3 migrating=$4 target=$5 rc
    local git_bin="${GIT_BIN:-git}"
    if [ "$force" = 1 ]; then
        MIGRATE_POLICY_REASON="DEPLOY_FORCE_MIGRATE_CHECK=1"
        return 1
    fi
    if ! [[ "$last_sha" =~ ^[0-9a-f]{40}$ ]] || [ -z "$last_id" ]; then
        MIGRATE_POLICY_REASON="no successful release on record to compare with"
        return 1
    fi
    if [ "$migrating" != "$last_id success" ]; then
        MIGRATE_POLICY_REASON="the last release to reach the migrate stage (${migrating:-none on record}) is not the last successful one (${last_id}), so the database may not match its migrations"
        return 1
    fi
    if ! [[ "$target" =~ ^[0-9a-f]{40}$ ]]; then
        MIGRATE_POLICY_REASON="no target commit to compare"
        return 1
    fi
    if ! "$git_bin" cat-file -e "${last_sha}^{commit}" 2>/dev/null; then
        MIGRATE_POLICY_REASON="the last successful commit ${last_sha:0:12} is not in this clone"
        return 1
    fi
    "$git_bin" diff --quiet "$last_sha" "$target" -- prisma/migrations 2>/dev/null && rc=0 || rc=$?
    case "$rc" in
        0)
            MIGRATE_POLICY_REASON="nothing under prisma/migrations changed since the last successful release ${last_sha:0:12} (${last_id})"
            return 0 ;;
        1)
            MIGRATE_POLICY_REASON="prisma/migrations changed since ${last_sha:0:12}"
            return 1 ;;
        *)
            MIGRATE_POLICY_REASON="git diff against ${last_sha:0:12} failed (exit ${rc})"
            return 1 ;;
    esac
}

# migrate_failure_kind <output of a failed `dc run ... prisma migrate deploy`>
# Prints what kind of failure it was. deploy.sh retries the first two (MIGRATION_RETRIES times) and
# fails the release at once on the third:
#   no-prisma    Prisma never printed anything: the container did not start (a dockerd or compose
#                error while the host is still extracting the pull, e.g. "Error response from daemon:
#                ... context deadline exceeded"), or printed nothing at all. Nothing can have run.
#                Reported, once the retries run out, as "migration container did not start".
#   unreachable  Prisma ran but never got as far as the migrations: its connection errors (P1000
#                authentication, P1001 cannot reach, P1002 timed out (also its advisory-lock wait),
#                P1003 no such database, P1010 access denied, P1011 TLS, P1017 connection closed),
#                or Postgres refusing the connection while it starts, stops or recovers (57P03) or
#                has no slot left (53300, "too many clients already"), or a refused or reset
#                connection. Reported as "database not reachable", as the old `migrate status` loop did.
#   failed       Everything else, as "database migration failed": any sign a migration started
#                (`Applying migration`, "have been applied"), Prisma's migration-state errors (P3xxx:
#                P3009 a failed migration on record, P3018 one that failed now), a lock_timeout, and
#                Prisma output it does not recognise. Retrying a `migrate deploy` would not replay a
#                failed migration (Prisma refuses with P3009), but an error nobody has classified
#                stops the release and goes to the migration recovery runbook.
# A sign that a migration started wins over everything else.
migrate_failure_kind() {
    local out="$1"
    if printf '%s\n' "$out" | grep -qE 'Applying migration|migrations? (have|has) been applied|\bP3[0-9]{3}\b|lock timeout'; then
        echo failed
    elif ! printf '%s\n' "$out" | grep -qE 'Prisma schema loaded|Environment variables loaded|Datasource "|\bP[0-9]{4}\b|[Ss]chema engine|migrations? found|\bPrisma\b'; then
        echo no-prisma
    elif printf '%s\n' "$out" | grep -qE '\bP10(00|01|02|03|10|11|17)\b|Can.t reach database server|the database system is (starting up|shutting down|in recovery mode|not yet accepting connections)|\b57P03\b|too many clients already|remaining connection slots are reserved|\b53300\b|ECONNREFUSED|ECONNRESET|[Cc]onnection refused|[Cc]onnection reset by peer'; then
        echo unreachable
    else
        echo failed
    fi
}

# migrate_output_unreachable <output>: 0 when migrate_failure_kind says `unreachable` (kept for callers that ask only that).
migrate_output_unreachable() {
    [ "$(migrate_failure_kind "$1")" = unreachable ]
}
