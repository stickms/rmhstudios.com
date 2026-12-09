#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# rmhstudios — nightly PostgreSQL logical backup → Cloudflare R2.
#
# WHY THIS EXISTS: as of the 2026-07 audits the repo had NO database backups of
# any kind (no pg_dump, no WAL archiving) — a host/disk failure meant total,
# unrecoverable loss of all user data. This script is the "stop the bleeding"
# logical-backup leg; pair it with WAL archiving (see deploy/backup/README.md)
# for point-in-time recovery. It is the P0 precondition for every schema-
# touching phase of the rewrite (docs/archive/2026/full-rewrite-design-2026-07-18.md §2.3).
#
# It runs OUTSIDE the sandboxed CD deploy (the webhook deploy.sh runs under
# ProtectSystem=strict and cannot reach host credentials or run long jobs), as a
# privileged systemd timer on the VPS — same pattern as rmhstudios-perf-tuning.
#
# Idempotent + fail-closed: missing credentials abort with a non-zero exit
# BEFORE any dump, so a misconfigured host is loud, never silently backup-less.
#
# Required env (systemd EnvironmentFile, chmod 600 — NEVER commit values):
#   DATABASE_URL            postgres connection string (or PG* below)
#   R2_ACCOUNT_ID           Cloudflare account id (for the S3 endpoint)
#   R2_ACCESS_KEY_ID        R2 token scoped to the backup bucket (Object R/W)
#   R2_SECRET_ACCESS_KEY    "
#   R2_BACKUP_BUCKET        e.g. rmh-db-backups
# Optional:
#   BACKUP_RETAIN_DAILY     dailies to keep (default 30)
#   BACKUP_RETAIN_MONTHLY   month-1 snapshots to keep (default 12)
#   BACKUP_TMPDIR           scratch dir (default /var/tmp; the unit gives the
#                           service a private /var/tmp, PrivateTmp=yes)
#   BACKUP_AGE_RECIPIENTS_FILE  an age recipients file (age >= 1.3; generate the
#                           key off the host with `age-keygen -pq`, so the
#                           recipient is the post-quantum hybrid ML-KEM-768 +
#                           X25519 `age1pq1...`). When set, the dump is encrypted
#                           as it is written (`pg_dump | age`), no plaintext
#                           touches disk, and the object is uploaded as
#                           `.dump.age`. Fails closed if age or the file is
#                           missing. Classical `age1…` recipients are refused:
#                           one would make every dump only as strong as X25519
#                           (docs/security/post-quantum.md). Unset: plaintext,
#                           with a warning (README).
#   BACKUP_REQUIRE_ENCRYPTION=1
#                           fail instead of uploading a plaintext dump when no
#                           recipients file is set (turn on once age is set up).
#
# Scratch files: `umask 077` and a private `mktemp -d` directory, so the dump is
# never readable by another local account while it is written and uploaded.
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail
umask 077

# On-call (deploy/oncall-send.sh): a successful run checks in as "pg-backup";
# the off-box watchdog pages Sev2 (A04) after 26h without one. A failed run
# also raises a Sev3 (BACKUP) right away, so the morning digest names the
# cause instead of just the silence. Best effort — never changes our exit code.
ONCALL_SEND="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/oncall-send.sh"
oncall() { [ -f "$ONCALL_SEND" ] && bash "$ONCALL_SEND" "$@" || true; }
# The one EXIT trap: it removes the scratch directory AND raises the alert. (A
# second `trap ... EXIT` further down used to replace this one, so the Sev3
# never fired.)
WORKDIR=""
on_exit() {
  local rc=$?
  [ -z "$WORKDIR" ] || rm -rf -- "$WORKDIR"
  if [ "$rc" -ne 0 ]; then
    oncall alert firing BACKUP 3 "Nightly database backup failed" "pg-backup.sh exited $rc on $(hostname) — journalctl -u rmh-db-backup.service -n 100"
  fi
}
trap on_exit EXIT

fail() {
  echo "pg-backup: FATAL: $*" >&2
  exit 1
}

# ── Fail-closed credential/tool checks (before any work) ─────────────────────
: "${DATABASE_URL:=}"
if [[ -z "$DATABASE_URL" ]]; then
  : "${PGHOST:?set DATABASE_URL or PGHOST/PGDATABASE/PGUSER}"
  : "${PGDATABASE:?set DATABASE_URL or PGDATABASE}"
fi
: "${R2_ACCOUNT_ID:?R2_ACCOUNT_ID is required}"
: "${R2_ACCESS_KEY_ID:?R2_ACCESS_KEY_ID is required}"
: "${R2_SECRET_ACCESS_KEY:?R2_SECRET_ACCESS_KEY is required}"
: "${R2_BACKUP_BUCKET:?R2_BACKUP_BUCKET is required}"
command -v pg_dump >/dev/null || fail "pg_dump not found (install postgresql-client)"
command -v aws >/dev/null || fail "aws CLI not found (install awscli; used for the R2 S3 API)"

# ── Optional client-side post-quantum encryption (checked before any dump) ───
AGE_RECIPIENTS="${BACKUP_AGE_RECIPIENTS_FILE:-}"
PQ_COUNT=0
if [[ -n "$AGE_RECIPIENTS" ]]; then
  command -v age >/dev/null || fail "BACKUP_AGE_RECIPIENTS_FILE is set but age is not installed (age >= 1.3)"
  [[ -r "$AGE_RECIPIENTS" && -s "$AGE_RECIPIENTS" ]] || fail "BACKUP_AGE_RECIPIENTS_FILE ($AGE_RECIPIENTS) is not a readable, non-empty file"
  AGE_VERSION="$(age --version 2>/dev/null | head -n1 || true)"
  if [[ "$AGE_VERSION" =~ ^v?([0-9]+)\.([0-9]+) ]]; then
    (( BASH_REMATCH[1] > 1 || (BASH_REMATCH[1] == 1 && BASH_REMATCH[2] >= 3) )) \
      || fail "age ${AGE_VERSION} is too old: post-quantum (age1pq1…) recipients need age >= 1.3"
  fi
  # Same format age reads: one recipient per line, blank and `#` lines ignored.
  while IFS= read -r line || [[ -n "$line" ]]; do
    line="${line#"${line%%[![:space:]]*}"}"
    line="${line%"${line##*[![:space:]]}"}"
    [[ -z "$line" || "$line" == \#* ]] && continue
    [[ "$line" =~ ^age1pq1[0-9a-z]+$ ]] \
      || fail "BACKUP_AGE_RECIPIENTS_FILE has a line that is not one post-quantum recipient (${line:0:10}…); list only age1pq1… keys from age-keygen -pq, one per line"
    PQ_COUNT=$((PQ_COUNT + 1))
  done < "$AGE_RECIPIENTS"
  (( PQ_COUNT > 0 )) || fail "BACKUP_AGE_RECIPIENTS_FILE ($AGE_RECIPIENTS) lists no recipients"
elif [[ "${BACKUP_REQUIRE_ENCRYPTION:-0}" == "1" ]]; then
  fail "BACKUP_REQUIRE_ENCRYPTION=1 but BACKUP_AGE_RECIPIENTS_FILE is not set"
fi

RETAIN_DAILY="${BACKUP_RETAIN_DAILY:-30}"
RETAIN_MONTHLY="${BACKUP_RETAIN_MONTHLY:-12}"
TMPDIR="${BACKUP_TMPDIR:-/var/tmp}"
ENDPOINT="https://${R2_ACCOUNT_ID}.r2.cloudflarestorage.com"

export AWS_ACCESS_KEY_ID="$R2_ACCESS_KEY_ID"
export AWS_SECRET_ACCESS_KEY="$R2_SECRET_ACCESS_KEY"
export AWS_DEFAULT_REGION="auto"
export AWS_EC2_METADATA_DISABLED="true"

# `date -u` is deterministic here (host cron), unlike the sandboxed build.
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
DAY="$(date -u +%Y-%m-%d)"
DOM="$(date -u +%d)"
WORKDIR="$(mktemp -d "${TMPDIR}/rmh-backup.XXXXXX")" || fail "could not create a scratch directory under ${TMPDIR}"
chmod 700 "$WORKDIR"
EXT="dump"
[[ -z "$AGE_RECIPIENTS" ]] || EXT="dump.age"
DUMP="${WORKDIR}/rmh-${STAMP}.${EXT}"

dump_db() {
  if [[ -n "$DATABASE_URL" ]]; then
    pg_dump --format=custom --compress=9 --no-owner --no-privileges "$@" "$DATABASE_URL"
  else
    pg_dump --format=custom --compress=9 --no-owner --no-privileges "$@"
  fi
}

if [[ -n "$AGE_RECIPIENTS" ]]; then
  echo "pg-backup: dumping (custom format, compressed, age-encrypted to ${PQ_COUNT} post-quantum recipient(s)) → $DUMP"
  # pipefail is on: a failed pg_dump fails the run even though age exits 0.
  dump_db | age --encrypt -R "$AGE_RECIPIENTS" -o "$DUMP"
else
  echo "pg-backup: WARNING: BACKUP_AGE_RECIPIENTS_FILE is not set; uploading an UNENCRYPTED dump (deploy/backup/README.md)" >&2
  echo "pg-backup: dumping (custom format, compressed) → $DUMP"
  dump_db --file="$DUMP"
fi

SIZE="$(stat -c%s "$DUMP" 2>/dev/null || echo 0)"
[[ "$SIZE" -gt 4096 ]] || fail "dump suspiciously small (${SIZE} bytes) — refusing to upload"

s3() { aws --endpoint-url "$ENDPOINT" s3 "$@"; }
s3api() { aws --endpoint-url "$ENDPOINT" s3api "$@"; }

DAILY_KEY="daily/${DAY}/rmh-${STAMP}.${EXT}"
echo "pg-backup: uploading s3://${R2_BACKUP_BUCKET}/${DAILY_KEY} (${SIZE} bytes)"
s3 cp "$DUMP" "s3://${R2_BACKUP_BUCKET}/${DAILY_KEY}"

# First backup of the month is also promoted to the monthly set.
if [[ "$DOM" == "01" ]]; then
  MONTHLY_KEY="monthly/$(date -u +%Y-%m)/rmh-${STAMP}.${EXT}"
  echo "pg-backup: promoting month-1 snapshot → ${MONTHLY_KEY}"
  s3 cp "s3://${R2_BACKUP_BUCKET}/${DAILY_KEY}" "s3://${R2_BACKUP_BUCKET}/${MONTHLY_KEY}"
fi

# ── Retention prune (idempotent; keeps newest N prefixes per class) ──────────
prune() {
  local class="$1" keep="$2"
  # List immediate date-prefixes under the class, drop the newest `keep`, delete the rest.
  mapfile -t prefixes < <(s3 ls "s3://${R2_BACKUP_BUCKET}/${class}/" 2>/dev/null \
    | awk '/PRE/ {print $2}' | sort)
  local total=${#prefixes[@]}
  (( total > keep )) || return 0
  local drop=$(( total - keep ))
  for ((i = 0; i < drop; i++)); do
    echo "pg-backup: pruning ${class}/${prefixes[$i]}"
    s3 rm --recursive "s3://${R2_BACKUP_BUCKET}/${class}/${prefixes[$i]}" >/dev/null
  done
}
prune daily "$RETAIN_DAILY"
prune monthly "$RETAIN_MONTHLY"

echo "pg-backup: OK ($DAILY_KEY)"
oncall heartbeat pg-backup
oncall alert resolved BACKUP 3 "Nightly database backup failed" "backed up ${DAILY_KEY} (${SIZE} bytes)"
