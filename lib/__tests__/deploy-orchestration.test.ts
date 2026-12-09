import { afterEach, describe, expect, it } from 'vitest';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { createHmac } from 'node:crypto';
import { recordRelease, promoteRelease, readState } from '../../deploy/release-state.mjs';
import { WIKI_LOGIN_LABEL } from '@/lib/wiki/sso.server';

// Execute the real orchestrator. Its Git, Docker, HTTP and hotswap boundaries
// are hermetic executables; no database, daemon or production service is touched.
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0))
    rmSync(dir, {
      recursive: true,
      force: true,
    });
});
const shaA = 'a'.repeat(40),
  shaB = 'b'.repeat(40),
  shaC = 'c'.repeat(40);
const posix = (value: string) =>
  value.replaceAll('\\', '/').replace(/^([A-Za-z]):/, (_, drive: string) => `/${drive.toLowerCase()}`);
const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const bash = process.platform === 'win32' ? 'C:/Program Files/Git/bin/bash.exe' : 'bash';

type FixtureOptions = {
  realFlock?: boolean;
  fakeDisk?: boolean;
  /** Extra lines for `.env.production`. */
  env?: string;
  /** The host's Apache vhost: 'same' as the release, 'differs', or 'differs' with the root sync unit installed. */
  apache?: 'same' | 'differs' | 'unit';
  /** Runs with the fixture written, just before deploy.sh starts (journal entries, a lock holder). */
  beforeRun?: (dir: string, stateDir: string) => void;
  /** `docker images <repo>` answers, by the repository's last path segment. */
  images?: Record<string, string>;
};

// Writes the hermetic host and returns how to start deploy.sh on it (`command(sha)`; '' is a branch-tip run).
function prepare(extra: Record<string, string> = {}, options: FixtureOptions = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-deploy-orchestration-'));
  dirs.push(dir);
  mkdirSync(join(dir, 'deploy'));
  mkdirSync(join(dir, 'bin'));
  copyFileSync(resolve('deploy.sh'), join(dir, 'deploy.sh'));
  copyFileSync(resolve('deploy/release-state.mjs'), join(dir, 'deploy/release-state.mjs'));
  mkdirSync(join(dir, 'deploy/apache'));
  writeFileSync(join(dir, 'deploy/apache/rmhstudios.conf'), 'ServerName release\n');
  mkdirSync(join(dir, 'sites'));
  if (options.apache)
    writeFileSync(
      join(dir, 'sites/rmhstudios.conf'),
      options.apache === 'same' ? 'ServerName release\n' : 'ServerName live\n',
    );
  // The root path unit, played by systemctl: enabled, it answers the deploy's request as sync-vhost.sh would.
  if (options.apache === 'unit')
    writeFileSync(
      join(dir, 'bin/systemctl'),
      `#!/bin/bash
[ "$1" = is-enabled ] || exit 1
( for _ in $(seq 1 200); do
    if [ -f "$MOCK_ROOT/.deploy-run/apache-request" ]; then
      echo "$(cat "$MOCK_ROOT/.deploy-run/apache-request") \${MOCK_APACHE_RESULT:-synced}" > "$MOCK_ROOT/.deploy-run/apache-done"; exit 0
    fi; sleep 0.05
  done ) > /dev/null 2>&1 &
exit 0
`,
      { mode: 0o755 },
    );
  writeFileSync(
    join(dir, '.env.production'),
    'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\nBETTER_AUTH_SECRET=fixture-auth-secret\n' +
      (options.env ?? ''),
  );
  // The live web container is compared with it (its time) before it may answer for the pool plan.
  writeFileSync(join(dir, 'docker-compose.yml'), 'services: {}\n');
  writeFileSync(join(dir, 'head'), shaA);
  writeFileSync(
    join(dir, 'deploy/hotswap-web.sh'),
    `#!/bin/bash
# The two halves deploy.sh runs: \`prepare\` in the background from the migration step, then \`flip\` (the rest of this
# mock). MOCK_PREPARE_EXIT: prepare's exit code; MOCK_PREPARE_HOLD=1: prepare waits until it is killed.
# MOCK_PREPARE_INFLIGHT=1: prepare is in a 3 s command (its \`compose run\`) and, as the real script, handles TERM
# only once that has returned, recording when (prepare-stopped).
case "\${1:-}" in
  prepare)
    echo "prepare $(date +%s%3N) \${DATABASE_POOL_SIZE:-unset}" >> "$MOCK_ROOT/prepares"
    echo '[hotswap] Prepared rmhstudios-prod-web-green on 7015 (mock).'
    if [ "\${MOCK_PREPARE_INFLIGHT:-0}" = 1 ]; then
      trap 'date +%s%3N > "$MOCK_ROOT/prepare-stopped"; exit 143' TERM
      sleep 3
      sleep 30 & wait
    fi
    if [ "\${MOCK_PREPARE_HOLD:-0}" = 1 ]; then exec sleep 30; fi
    exit "\${MOCK_PREPARE_EXIT:-0}" ;;
  discard) echo discard >> "$MOCK_ROOT/discards"; date +%s%3N > "$MOCK_ROOT/discard-at"; exit 0 ;;
  flip|'') echo "\${1:-all}" >> "$MOCK_ROOT/flips" ;;
esac
if [ "\${MOCK_LATE_FAILURE:-0}" = 1 ]; then
  while [ ! -s "$HEALTH_RESULT_FILE" ]; do sleep 0.02; done
  echo "\${MOCK_LATE_RESTARTS:-2}" > "$MOCK_ROOT/late-failure"
fi
# MOCK_BAKE_UNTIL_SECOND_LOOK=1: the bake lasts until the health job's second look has answered (at most 15 s).
if [ "\${MOCK_BAKE_UNTIL_SECOND_LOOK:-0}" = 1 ]; then
  for _ in $(seq 1 750); do [ -f "$HEALTH_RESULT_FILE.second" ] && break; sleep 0.02; done
  [ ! -f "$HEALTH_RESULT_FILE.second" ] || touch "$MOCK_ROOT/second-look-in-bake"
fi
# MOCK_BAKE_UNTIL_TAIL=1: the bake starts, and lasts until the best-effort tail has started the wiki (at most 10 s).
if [ "\${MOCK_BAKE_UNTIL_TAIL:-0}" = 1 ]; then
  echo '::deploy-stage::bake'
  for _ in $(seq 1 500); do grep -q 'up -d --no-build mediawiki' "$MOCK_ROOT/docker.log" 2>/dev/null && break; sleep 0.02; done
  ! grep -q 'up -d --no-build mediawiki' "$MOCK_ROOT/docker.log" 2>/dev/null || touch "$MOCK_ROOT/tail-in-bake"
fi
echo swap >> "$MOCK_ROOT/swaps"
# MOCK_FLIP_UNPROVEN=1: the flip did not land and Apache did not confirm the revert either (both containers kept).
if [ "\${MOCK_FLIP_UNPROVEN:-0}" = 1 ]; then echo '::deploy-event::flip-revert-unproven'; exit 4; fi
printf '%s|%s|%s\\n' "\${DEPLOY_QUEUE_FILE:-}" "\${DEPLOY_PID:-}" "\${DEPLOY_HOLDER_SHA:-}" > "$MOCK_ROOT/hotswap-env"
# MOCK_NEWER_QUEUED: a newer request finds the lock held while this deploy swaps, and writes the queue file.
if [ -n "\${MOCK_NEWER_QUEUED:-}" ]; then printf '%s' "$MOCK_NEWER_QUEUED" > "$DEPLOY_QUEUE_FILE"; fi
echo ::deploy-event::traffic-moved
# MOCK_GATE=1: the smoke gate passes here, and the bake goes on (deploy.sh validates meanwhile) until MOCK_BAKE_UNTIL
# names a file that exists (at most 10 s), then ends with MOCK_SWAP_EXIT (3 after a \`rolledback\` event, as rollback()).
# MOCK_ROLLBACK_STARTED=1: a rollback starts right after the gate (rollback()'s first event).
# MOCK_BAKE_UNTIL_HEALTH=1: the bake ends once the health job's first wave has answered, while deploy.sh is still in
# its health stage. MOCK_BIG_LOG=1: more output than a pipe holds (rollback()'s container logs), written while
# deploy.sh reads nothing; the journal at the end of that write is kept. MOCK_TERM_DEPLOY=1: deploy.sh is stopped (TERM)
# once the bake has lasted until MOCK_BAKE_UNTIL, and the bake ends after that.
if [ "\${MOCK_GATE:-0}" = 1 ]; then
  echo '::deploy-stage::bake'
  echo '::deploy-event::smoke-gate-passed'
  [ "\${MOCK_ROLLBACK_STARTED:-0}" != 1 ] || echo '::deploy-event::rollback-started'
  if [ "\${MOCK_BIG_LOG:-0}" = 1 ]; then
    big=$(printf '%01100d' 0)
    for _ in $(seq 1 100); do echo "[hotswap]   new> $big"; done
    cp "$DEPLOY_STATE_DIR/release-candidate.json" "$MOCK_ROOT/journal-at-big-log"
  fi
  if [ "\${MOCK_BAKE_UNTIL_HEALTH:-0}" = 1 ]; then
    for _ in $(seq 1 500); do [ -s "$HEALTH_RESULT_FILE" ] && break; sleep 0.02; done
  fi
  if [ -n "\${MOCK_BAKE_UNTIL:-}" ]; then
    for _ in $(seq 1 500); do [ -e "$MOCK_ROOT/\${MOCK_BAKE_UNTIL}" ] && break; sleep 0.02; done
  fi
  if [ "\${MOCK_TERM_DEPLOY:-0}" = 1 ]; then kill -TERM "$DEPLOY_PID"; sleep 0.5; fi
  [ -e "$MOCK_ROOT/journal-at-bake-end" ] || cp "$DEPLOY_STATE_DIR/release-candidate.json" "$MOCK_ROOT/journal-at-bake-end" 2>/dev/null || true
  [ "\${MOCK_SWAP_EXIT:-0}" != 3 ] || echo '::deploy-event::rolledback'
fi
if [ "\${MOCK_BAKE_CUT:-0}" = 1 ]; then
  echo '::deploy-stage::bake'
  echo '::deploy-note::bake cut short at 2m 10s: a newer release is waiting (7/7 probes ok)'
  echo '::deploy-event::bake-cut-short'
fi
exit "\${MOCK_SWAP_EXIT:-0}"
`,
  );
  writeFileSync(
    join(dir, 'bin/git'),
    `#!/bin/bash
set -e
case "$1" in
  fetch)
    if [ "$3" = "${shaB}" ] && [ "\${MOCK_UNREACHABLE:-0}" = 1 ]; then exit 1; fi
    # MOCK_LOCK_WAITER=1: once this deploy holds the lock, another request blocks on it (flock(1) on the lock file, as
    # a deploy.sh does) and records whether this deploy had already swapped when it got the lock.
    if [ "\${MOCK_LOCK_WAITER:-0}" = 1 ] && [ ! -f "$MOCK_ROOT/waiter-started" ]; then
      touch "$MOCK_ROOT/waiter-started"
      ( exec 200>&-; flock "$DEPLOY_LOCKFILE" bash -c 'if [ -f "$MOCK_ROOT/swaps" ]; then echo after; else echo during; fi > "$MOCK_ROOT/waiter"; sleep 0.5' ) > /dev/null 2>&1 &
      sleep 0.3
    fi ;;
  checkout) ;;
  # MOCK_MISSING: commits the clone does not have (space-separated).
  cat-file) [ "\${MOCK_UNREACHABLE:-0}" != 1 ] && [[ " \${MOCK_MISSING:-} " != *" \${3%\\^*} "* ]] ;;
  # MOCK_ANCESTOR=1: the requested commit is an ancestor of the live one (a late webhook). MOCK_ANCESTOR_PAIRS
  # instead lists exactly which commit is an ancestor of which ("older:newer", space-separated).
  merge-base)
    if [ -n "\${MOCK_ANCESTOR_PAIRS:-}" ]; then [[ " $MOCK_ANCESTOR_PAIRS " == *" $3:$4 "* ]] || exit 1
    else [ "\${MOCK_ANCESTOR:-0}" = 1 ] || exit 1; fi ;;
  # deploy/migrate-policy.sh: 1 = prisma/migrations changed (the check runs), 0 = unchanged.
  diff) exit "\${MOCK_MIGRATIONS_DIFF:-1}" ;;
  rev-parse)
    if [ "$2" = --verify ]; then [[ " \${MOCK_MISSING:-} " != *" \${4%\\^*} "* ]] || exit 1; printf '%s' "\${4%\\^*}";
    elif [ "$2" = --is-shallow-repository ]; then echo false;
    elif [ "$2" = --short ]; then cut -c1-12 "$MOCK_ROOT/head";
    else cat "$MOCK_ROOT/head"; fi ;;
  reset)
    target="$3"; [ "$target" != origin/main ] || target="${shaC}"
    printf '%s' "$target" > "$MOCK_ROOT/head"
    if [ "\${MOCK_SELF_UPDATE:-0}" = 1 ] && [ ! -f "$MOCK_ROOT/updated" ]; then
      touch "$MOCK_ROOT/updated"; printf '\\n# script update\\n' >> "$MOCK_ROOT/deploy.sh"
    fi ;;
  log) echo fixture ;;
esac
`,
    {
      mode: 0o755,
    },
  );
  writeFileSync(
    join(dir, 'bin/docker'),
    `#!/bin/bash
printf '%s\\n' "$*" >> "$MOCK_ROOT/docker.log"
[ -z "\${STATUS_EXCHANGE_URL:-}" ] || echo "$STATUS_EXCHANGE_URL" >> "$MOCK_ROOT/status-exchange-url"
# The wiki's keys as compose would interpolate them.
case "$*" in *'--profile wiki up'*)
  printf '%s|%s\\n' "\${WIKI_SECRET_KEY:-}" "\${WIKI_LOGIN_KEY:-}" >> "$MOCK_ROOT/wiki-env" ;;
esac
# The web pool size the fleet bring-up interpolates (what the pool sizing exported).
# MOCK_UP_FAIL=1: that bring-up fails (the deploy ends before its web flip).
case "$*" in *'up -d --no-build --remove-orphans --scale web=0'*)
  echo "\${DATABASE_POOL_SIZE:-unset}" > "$MOCK_ROOT/up-pool"
  if [ "\${MOCK_UP_FAIL:-0}" = 1 ]; then echo 'Error response from daemon: fixture' >&2; exit 1; fi ;;
esac
if [ "$1" = images ]; then
  f="$MOCK_ROOT/images-\${2##*/}"; [ ! -f "$f" ] || cat "$f"; exit 0
fi
case "$*" in
  # The pool-sizing step: MOCK_DB_BUDGET is what scripts/db-connection-budget.mjs printed (empty = nothing).
  *db-connection-budget*) [ -z "\${MOCK_DB_BUDGET:-}" ] || echo "$MOCK_DB_BUDGET"; exit 0 ;;
  # The live web container: MOCK_LIVE_WEB is its "<running> <Created>" (empty = there is none).
  *'{{.State.Running}} {{.Created}}'*) [ -z "\${MOCK_LIVE_WEB:-}" ] || echo "$MOCK_LIVE_WEB"; exit 0 ;;
  # Its environment: MOCK_LIVE_ENV, by default the fixture's DATABASE_URL.
  *'{{range .Config.Env}}'*) printf '%s\\n' "\${MOCK_LIVE_ENV-DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh}"; exit 0 ;;
  # The same script piped into it: MOCK_LIVE_BUDGET is its answer, MOCK_LIVE_EXIT its exit code.
  'exec -i '*'--input-type=module -')
    cat > "$MOCK_ROOT/live-budget-script"
    [ -z "\${MOCK_LIVE_BUDGET:-}" ] || echo "$MOCK_LIVE_BUDGET"; exit "\${MOCK_LIVE_EXIT:-0}" ;;
esac
# An image by digest is on disk once pulled, or when MOCK_ON_DISK names it ('all': every one).
if [ "$1 $2" = 'image inspect' ] && [ $# = 3 ] && [[ "$3" == *@sha256:* ]]; then
  [ "\${MOCK_ON_DISK:-}" = all ] || [[ " \${MOCK_ON_DISK:-} " == *" $3 "* ]] || grep -qxF "$3" "$MOCK_ROOT/on-disk" 2>/dev/null
  exit $?
fi
if [ "$1" = pull ]; then
  # no-space: fails until the deploy has reclaimed (builder prune -af), or always
  if [ "\${MOCK_PULL_NOSPACE:-}" = always ] || { [ "\${MOCK_PULL_NOSPACE:-}" = 1 ] && [ ! -f "$MOCK_ROOT/reclaimed" ]; }; then
    echo 'write /var/lib/docker/tmp/layer: no space left on device' >&2; exit 1
  fi
  if [ "\${MOCK_PULL_FAIL:-0}" = 1 ]; then echo 'manifest unknown' >&2; exit 1; fi
  case "$2" in *rmhstudios-exchange*)
    if [ "\${MOCK_PULL_FAIL_EXCHANGE:-0}" = 1 ]; then echo 'manifest unknown' >&2; exit 1; fi ;;
  esac
  echo "$2" >> "$MOCK_ROOT/on-disk"
fi
case "$*" in
  *'image inspect'*-exchange:latest*)
    [ "\${MOCK_NO_EXCHANGE_IMAGE:-0}" != 1 ] || exit 1 ;;
  *'builder prune -af'*) touch "$MOCK_ROOT/reclaimed" ;;
  *'image prune -f'*)
    # MOCK_PRUNE_WAITS_FOR_CARD=1: the prune (work after \`validated\`) waits up to 8 s for the success card.
    if [ "\${MOCK_PRUNE_WAITS_FOR_CARD:-0}" = 1 ]; then
      for _ in $(seq 1 400); do grep -q 'deploy succeeded' "$MOCK_ROOT/discord.log" 2>/dev/null && { touch "$MOCK_ROOT/card-before-prune"; break; }; sleep 0.02; done
    fi ;;
  *'migrate deploy'*)
    # MOCK_MIGRATE_NOSTART=n: the first n containers never start (a daemon error, nothing from Prisma; n = always).
    if [ -n "\${MOCK_MIGRATE_NOSTART:-}" ]; then
      n=$(( $(cat "$MOCK_ROOT/migrate-nostart" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$MOCK_ROOT/migrate-nostart"
      if [ "$MOCK_MIGRATE_NOSTART" = always ] || [ "$n" -le "$MOCK_MIGRATE_NOSTART" ]; then
        # MOCK_MIGRATE_SILENT=1: killed before it printed anything (an OOM kill while the pull extracts).
        [ "\${MOCK_MIGRATE_SILENT:-0}" != 1 ] || exit 137
        echo 'Error response from daemon: failed to create task for container: context deadline exceeded' >&2; exit 1
      fi
    fi
    # MOCK_MIGRATE_UNREACHABLE=n: the first n attempts cannot reach the database (always, with n = always).
    if [ -n "\${MOCK_MIGRATE_UNREACHABLE:-}" ]; then
      n=$(( $(cat "$MOCK_ROOT/migrate-attempts" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$MOCK_ROOT/migrate-attempts"
      if [ "$MOCK_MIGRATE_UNREACHABLE" = always ] || [ "$n" -le "$MOCK_MIGRATE_UNREACHABLE" ]; then
        echo "Error: P1001: Can't reach database server at db:5432"; exit 1
      fi
    fi
    if [ "\${MOCK_MIGRATION_FAIL:-0}" = 1 ]; then echo 'The \x60unsafe_migration\x60 migration started at 2026-10-23 failed'; echo P3009; exit 1; fi
    echo 'No pending migrations to apply.' ;;
  *'{{.DockerRootDir}}'*) echo "$MOCK_ROOT" ;;
  *' ps -q exchange'*) echo fixture-exchange ;;
  *'{{.State.Health.Status}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_HEALTH:-healthy}" ;;
  *'{{.State.Status}} {{.RestartCount}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_STATE:-running 0}" ;;
  *'--profile exchange up'*)
    if [ "\${MOCK_EXCHANGE_UP_FAIL:-0}" = 1 ]; then echo 'no such image: rmhstudios-prod-exchange:latest' >&2; exit 1; fi ;;
  *'{{.State.Running}} {{.RestartCount}}'*)
    # MOCK_FLAP_UNTIL=k: the workers restart from the first look on, one restart per look, until k restarts (then
    # they are stable). With k >= 6 the first wave (3 baseline looks, 3 more after) fails every worker.
    if [ -n "\${MOCK_FLAP_UNTIL:-}" ] && [ ! -f "$MOCK_ROOT/restored" ]; then
      n=$(( $(cat "$MOCK_ROOT/flaps" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$MOCK_ROOT/flaps"
      echo "true $(( n < MOCK_FLAP_UNTIL ? n : MOCK_FLAP_UNTIL ))"
    elif [ -f "$MOCK_ROOT/late-failure" ] && [ ! -f "$MOCK_ROOT/restored" ]; then
      n=$(cat "$MOCK_ROOT/late-failure"); echo "true $n"
      # A crash loop keeps restarting: every look at the container sees one more restart.
      [ "\${MOCK_LATE_GROWS:-0}" != 1 ] || echo $((n + 1)) > "$MOCK_ROOT/late-failure"
    else echo 'true 0'; fi ;;
  *'--profile wiki up -d --no-build'*)
    if [ "\${MOCK_WIKI_START_FAIL:-0}" = 1 ]; then echo 'no such image: rmhstudios-prod-mediawiki:latest' >&2; exit 1; fi ;;
  *' up -d '*)
    [ ! -f "$MOCK_ROOT/late-failure" ] || touch "$MOCK_ROOT/restored"
    # The non-web rollback's bring-up (the fleet's, after the flapping started) restores stable workers.
    case "$*" in *'--scale web=0'*) [ ! -f "$MOCK_ROOT/flaps" ] || touch "$MOCK_ROOT/restored" ;; esac ;;
  *' ps -q '*) echo fixture-worker ;;
  *'{{.State.Status}} {{.RestartCount}}'*) echo "\${MOCK_WIKI_STATE:-running 0}" ;;
  *'{{.RestartCount}}'*) echo 0 ;;
  *'{{.State.Health.Status}}'*) echo "\${MOCK_WIKI_HEALTH:-healthy}" ;;
  *'--profile wiki build'*)
    # MOCK_WIKI_BUILD_WAITER: a deploy queues (this queue file) while the build runs, and the build would take a minute.
    if [ -n "\${MOCK_WIKI_BUILD_WAITER:-}" ]; then printf '%b' "$MOCK_WIKI_BUILD_WAITER" > "$DEPLOY_QUEUE_FILE"; exec sleep 60; fi
    if [ "\${MOCK_WIKI_FAIL:-0}" = 1 ]; then echo 'failed to solve: mediawiki:1.43: not found' >&2; exit 1; fi ;;
esac
`,
    {
      mode: 0o755,
    },
  );
  // Discord (only when a test sets DISCORD_WEBHOOK_URL to discord.test): every call is logged with its payload.
  writeFileSync(
    join(dir, 'bin/curl'),
    `#!/bin/bash
case "$*" in *discord.test*) printf '%s\\n' "$*" >> "$MOCK_ROOT/discord.log"; printf '{"id":"1"}\\n200' ;; esac
# MOCK_NOTIFY_PROBE=1: the success card records what the log it attaches holds.
if [ "\${MOCK_NOTIFY_PROBE:-0}" = 1 ]; then
  case "$*" in *'deploy succeeded'*)
    for a in "$@"; do case "$a" in file=@*) f="\${a#file=@}"; f="\${f%%;*}" ;; esac; done
    if [ -s "\${f:-}" ] && grep -q 'recorded as a success' "$f"; then echo log-attached; else echo log-missing; fi >> "$MOCK_ROOT/notify-probe" ;;
  esac
fi
exit 0
`,
    {
      mode: 0o755,
    },
  );
  // mv passes through; a move onto the queue file is logged with what the moved file held at that moment.
  writeFileSync(
    join(dir, 'bin/mv'),
    `#!/bin/bash
if [ "\${@: -1}" = "\${DEPLOY_QUEUE_FILE:-}" ]; then { printf '%s\\n' "$*"; cat "\${@: -2:1}"; } >> "$MOCK_ROOT/mv.log"; fi
command -p mv "$@"
`,
    { mode: 0o755 },
  );
  // The prefetch the deploy starts while it waits for the lock: records what it was asked for, and when.
  writeFileSync(
    join(dir, 'deploy/prefetch-images.sh'),
    '#!/bin/bash\necho "$(date +%s%3N)|$PREFETCH_RUN_ID|$PREFETCH_LOCK_WAIT_SECONDS|$*" >> "$MOCK_ROOT/prefetch.log"\n',
  );
  copyFileSync(resolve('deploy/migrate-policy.sh'), join(dir, 'deploy/migrate-policy.sh'));
  mkdirSync(join(dir, 'scripts'));
  copyFileSync(resolve('scripts/db-connection-budget.mjs'), join(dir, 'scripts/db-connection-budget.mjs'));
  for (const [repo, lines] of Object.entries(options.images ?? {})) writeFileSync(join(dir, `images-${repo}`), lines);
  // These cases enter with the deployment lock acquired. The stale observer
  // must still check serving identity inside that critical section.
  if (!options.realFlock)
    writeFileSync(join(dir, 'bin/flock'), '#!/bin/bash\nexit 0\n', {
      mode: 0o755,
    });
  // Disk is the one thing the host really controls: report 1G free until the deploy
  // has cleared the BuildKit cache, then 50G, so the reclaim ladder can be observed.
  if (options.fakeDisk)
    writeFileSync(
      join(dir, 'bin/df'),
      `#!/bin/bash
if [ -f "$MOCK_ROOT/reclaimed" ]; then n=50; else n=1; fi
case "$*" in *--output=size*) printf 'Size\\n100G\\n' ;; *) printf 'Avail\\n%sG\\n' "$n" ;; esac
`,
      {
        mode: 0o755,
      },
    );
  // A stand-in for the 15-minute watcher: it outlives the deploy, as the real one does.
  writeFileSync(
    join(dir, 'deploy/post-deploy-guard.sh'),
    '#!/bin/bash\necho $$ > "$MOCK_ROOT/guard.pid"\nexec sleep 30\n',
    {
      mode: 0o755,
    },
  );
  const stateDir = join(dir, '.deploy/releases');
  recordRelease(stateDir, 'release-previous', shaA, 'queued');
  recordRelease(stateDir, 'release-previous', shaA, 'migrate');
  promoteRelease(stateDir, 'release-previous', '');
  recordRelease(stateDir, 'release-previous', shaA, 'success');
  const env = {
    ...process.env,
    REPO_DIR: posix(dir),
    MOCK_ROOT: posix(dir),
    DEPLOY_STATE_DIR: posix(stateDir),
    DEPLOY_RELEASE_ID: 'release-candidate',
    DEPLOY_LOCKFILE: posix(join(dir, 'lock')),
    DEPLOY_QUEUE_FILE: posix(join(dir, 'queue')),
    DISCORD_WEBHOOK_URL: '',
    GITHUB_TOKEN: '',
    INTERNAL_API_SECRET: '',
    DEPLOY_PULL_RESERVE_GB: '0',
    DEPLOY_HEADROOM_GB: '0',
    WORKER_SETTLE_SECONDS: '0',
    POST_DEPLOY_GUARD: '0',
    GUARD_LOG: posix(join(dir, 'guard.log')),
    APACHE_SITES_DIR: posix(join(dir, 'sites')),
    SYSTEMCTL_BIN: posix(join(dir, 'bin/systemctl')),
    DEPLOY_APACHE_SYNC_WAIT_SECONDS: '3',
    ACTIVE_CONF: posix(join(dir, 'active.conf')),
    ...extra,
  };
  options.beforeRun?.(dir, stateDir);
  const command = (sha: string) =>
    `PATH=${quote(posix(join(dir, 'bin')))}:${quote(posix(dirname(process.execPath)))}:"$PATH"; export PATH; exec bash ${quote(posix(join(dir, 'deploy.sh')))} production ${quote(sha)}`;
  return { dir, env, stateDir, command };
}

function fixture(extra: Record<string, string> = {}, options: FixtureOptions & { sha?: string } = {}) {
  const { dir, env, stateDir, command } = prepare(extra, options);
  const result = spawnSync(bash, ['--noprofile', '--norc', '-c', command(options.sha ?? shaB)], {
    env,
    encoding: 'utf8',
    timeout: 20_000,
  });
  return {
    dir,
    result,
    stateDir,
    docker: existsSync(join(dir, 'docker.log')) ? readFileSync(join(dir, 'docker.log'), 'utf8') : '',
  };
}

const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
// Polls (up to 8 s) until the file exists and passes the check: for what a background job writes after deploy.sh exits.
async function settled(path: string, ready: (text: string) => boolean = () => true) {
  for (let i = 0; i < 400; i++) {
    if (existsSync(path) && ready(readFileSync(path, 'utf8'))) break;
    await pause(20);
  }
  return existsSync(path) ? readFileSync(path, 'utf8') : '';
}

describe('production deploy orchestration', () => {
  const pulls = (docker: string) => docker.split('\n').filter((line) => line.startsWith('pull '));
  // A pull can outgrow the up-front estimate and die mid-transfer. That is fixable
  // by freeing space, so reclaim and retry once instead of failing the release.
  it('reclaims and retries once when a pull runs out of disk', () => {
    const { result, docker } = fixture({
      MOCK_PULL_NOSPACE: '1',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('Pull ran out of disk');
    expect(pulls(docker)).toHaveLength(4);
    expect(docker.indexOf('builder prune -af')).toBeLessThan(docker.lastIndexOf('pull '));
  }, 25_000);
  // Freeing the build cache is cheap and enough here; deleting every unused image
  // would also remove the :rollback image the post-deploy rollback depends on.
  it('stops reclaiming once there is enough room and keeps the rollback images', () => {
    const { result, docker } = fixture(
      {
        DEPLOY_PULL_RESERVE_GB: '6',
        DEPLOY_HEADROOM_GB: '2',
      },
      {
        fakeDisk: true,
      },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain('builder prune -af');
    expect(docker).not.toContain('image prune -af');
    expect(result.stdout).toContain('After reclaim: 50G free');
  }, 25_000);
  it('retries a no-space pull only once', () => {
    const { result, docker, stateDir } = fixture({
      MOCK_PULL_NOSPACE: 'always',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(4);
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  // rmx-server rides along only when the release names its digest, and then only by that digest, never by tag.
  it('pulls the exchange image by its digest, and fails the release when that pull fails', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker, stateDir } = fixture({
      RELEASE_EXPECT_EXCHANGE_DIGEST: digest,
      MOCK_PULL_NOSPACE: 'always',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(6);
    expect(pulls(docker)).toContain(`pull ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(docker).not.toContain('pull ghcr.io/stickms/rmhstudios-exchange:');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  // The exchange is optional until its compose profile is on: its pull must not hold up a site deploy before then.
  it('goes on without the exchange image when its pull fails and the exchange profile is off', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker } = fixture({
      RELEASE_EXPECT_EXCHANGE_DIGEST: digest,
      MOCK_PULL_FAIL_EXCHANGE: '1',
    });
    expect(result.stdout).toContain('the exchange is off (no RMX_INTERNAL_SECRET), so the deploy goes on without it');
    expect(result.stdout).not.toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
    expect(result.stdout).toContain('Running database migrations');
    expect(docker).not.toContain(`tag ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(result.status, result.stdout + result.stderr).toBe(0);
  }, 25_000);
  // A host that never received the exchange image (a deploy without a digest) must not be left to a Docker Hub lookup.
  it('pulls the exchange by commit tag when the exchange is on, no digest was approved and the host has no image', () => {
    const { result, docker } = fixture({ MOCK_NO_EXCHANGE_IMAGE: '1' }, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange:${shaB}`);
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:latest`);
  }, 25_000);
  it('does not fail the release when that best-effort commit-tag pull fails', () => {
    const { result } = fixture(
      { MOCK_NO_EXCHANGE_IMAGE: '1', MOCK_PULL_FAIL_EXCHANGE: '1' },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('best-effort fallback');
    expect(result.stdout).not.toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
  }, 25_000);
  // 2026-12-04: pulling only when the host had no image kept #2007's host on a stale rmx-server forever.
  it('still pulls the commit tag over an exchange image the host already has when no digest was approved', () => {
    const { result, docker } = fixture({}, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange:${shaB}`);
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:latest`);
    expect(docker).toContain(
      `tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:${shaB.slice(0, 7)}`,
    );
    expect(result.stdout).toContain('no approved exchange digest');
    expect(result.stdout).toContain('webhook-server.cjs');
  }, 25_000);
  it('keeps the host exchange image when the commit-tag pull fails over an existing image', () => {
    const { result, docker } = fixture({ MOCK_PULL_FAIL_EXCHANGE: '1' }, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('best-effort fallback');
    expect(docker).not.toContain('tag ghcr.io/stickms/rmhstudios-exchange:');
  }, 25_000);
  it('pulls by the approved digest, not the commit tag, when the release carries one', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker } = fixture(
      { RELEASE_EXPECT_EXCHANGE_DIGEST: digest },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(docker).not.toContain('pull ghcr.io/stickms/rmhstudios-exchange:');
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange@${digest} rmhstudios-prod-exchange:latest`);
    expect(result.stdout).not.toContain('no approved exchange digest');
  }, 25_000);
  it('fails the release when the exchange pull fails and the exchange is on', () => {
    const { result, stateDir } = fixture(
      {
        RELEASE_EXPECT_EXCHANGE_DIGEST: `sha256:${'e'.repeat(64)}`,
        MOCK_PULL_FAIL_EXCHANGE: '1',
      },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(result.stdout).toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
    expect(result.stdout).not.toContain('Running database migrations');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  it('does not reclaim or retry when a pull fails for another reason', () => {
    const { result, docker } = fixture({
      MOCK_PULL_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(2);
    expect(docker).not.toContain('builder prune -af');
    expect(result.stdout).not.toContain('Pull ran out of disk');
  }, 25_000);
  // 2026-10-25: the disk filled mid-deploy, took Postgres down, and left containers
  // unable to start. The guard must reclaim the (otherwise never-cleaned) BuildKit
  // cache first and, if there is still not enough room, refuse BEFORE pulling.
  it('reclaims the build cache and refuses to pull when it cannot make room', () => {
    const { result, docker } = fixture({
      DEPLOY_PULL_RESERVE_GB: '999999',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).toContain('builder prune -af');
    expect(result.stdout).toContain('need ≥');
    expect(docker).not.toContain('pull ');
  }, 25_000);
  it('trims only old build cache, and nothing hard, when there is room', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toMatch(/builder prune -f --filter until=72h/);
    expect(docker).not.toContain('builder prune -af');
  }, 25_000);
  // RMexcHange (deploy/README.md "Enabling RMexcHange"): with its secret in the env file the engine is started in the
  // services stage with the rest of the fleet, then checked for health after the site is healthy. It is best-effort:
  // nothing about it may fail or roll back a release.
  const exchangeLines = (docker: string) => docker.split('\n').filter((line) => line.includes('--profile exchange'));
  const ON = { env: 'RMX_INTERNAL_SECRET=s3cret\n' };
  it('leaves the exchange alone while it has no secret', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(exchangeLines(docker)).toEqual([]);
  }, 25_000);
  it('starts the exchange in the services stage, before the swap, and checks it after', () => {
    const { result, docker, stateDir } = fixture({}, ON);
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const lines = docker.split('\n');
    const siteUp = lines.findIndex((l) => l.includes(' up -d ') && !l.includes('--profile'));
    const exchangeUps = lines.flatMap((l, i) =>
      l.includes('--profile exchange up -d --no-build exchange') ? [i] : [],
    );
    expect(siteUp).toBeGreaterThanOrEqual(0);
    expect(exchangeUps).toHaveLength(2);
    expect(exchangeUps[0]).toBe(siteUp + 1);
    const out = result.stdout;
    expect(out.indexOf('Starting the exchange engine')).toBeGreaterThan(-1);
    expect(out.indexOf('Starting the exchange engine')).toBeLessThan(out.indexOf('Hotswapping web container'));
    expect(out).toContain('Exchange engine is up');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // 2026-12-04: the deploy of 6fba84308 died during the bake and the exchange, then started only at the tail, was
  // never created.
  it('has created the exchange even when the swap fails', () => {
    const { result, docker } = fixture({ MOCK_SWAP_EXIT: '1' }, ON);
    expect(result.status).not.toBe(0);
    expect(docker).toContain('--profile exchange up -d --no-build exchange');
  }, 25_000);
  it('points the status page at the exchange only while the exchange is on', () => {
    const on = fixture({}, ON);
    expect(readFileSync(join(on.dir, 'status-exchange-url'), 'utf8')).toContain('http://exchange:7020/health');
    const off = fixture();
    expect(existsSync(join(off.dir, 'status-exchange-url'))).toBe(false);
  }, 40_000);
  it('keeps a release whose exchange does not come up healthy, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_EXCHANGE_HEALTH: 'unhealthy', DEPLOY_EXCHANGE_WAIT_SECONDS: '5' }, ON);
    expect(result.stdout).toContain("WARNING: the exchange container is 'unhealthy' after 5s");
    expect(result.stdout).toContain('the site deploy is unaffected');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  it('does not wait out an exchange that keeps restarting', () => {
    const { result } = fixture(
      { MOCK_EXCHANGE_HEALTH: 'starting', MOCK_EXCHANGE_STATE: 'restarting 3', DEPLOY_EXCHANGE_WAIT_SECONDS: '60' },
      ON,
    );
    expect(result.stdout).toContain(
      "WARNING: the exchange container is 'crash-looping (restarting, 3 restarts)' after 0s",
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
  }, 25_000);
  it('keeps a release whose exchange will not start, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_EXCHANGE_UP_FAIL: '1' }, ON);
    expect(result.stdout).toContain('WARNING: the exchange did not start in the services stage');
    expect(result.stdout).toContain('WARNING: the exchange did not start; the site deploy is unaffected.');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // The release's vhost reaches the host through the root rmh-apache-sync.path unit (deploy/apache/README.md).
  // Nothing about it may fail a release.
  describe('Apache vhost sync', () => {
    const request = (dir: string) => existsSync(join(dir, '.deploy-run/apache-request'));
    it('does nothing when the live vhost matches the release', () => {
      const { result, dir } = fixture({}, { apache: 'same' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Apache vhost is in sync with this release');
      expect(request(dir)).toBe(false);
    }, 25_000);
    it('warns loudly, and keeps the release, when the sync unit is not installed', () => {
      const { result, stateDir } = fixture({}, { apache: 'differs' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('rmh-apache-sync.path is not installed, so it was NOT synced');
      expect(result.stdout).toContain('sudo systemctl enable --now rmh-apache-sync.path');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);
    it('asks root to sync and logs the answer', () => {
      const { result } = fixture({}, { apache: 'unit' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Apache vhost synced from this release and Apache reloaded');
    }, 25_000);
    it('keeps the release when root restored the old vhost', () => {
      const { result, stateDir } = fixture({ MOCK_APACHE_RESULT: 'configtest-failed-restored' }, { apache: 'unit' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        "WARNING: ⚠ the Apache vhost sync did not install this release's vhost: configtest-failed-restored.",
      );
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);
    it('warns when there is no live vhost to sync', () => {
      const { result } = fixture();
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('WARNING: no live Apache vhost');
    }, 25_000);
  });
  // The wiki (docs/wiki.md) is built on the host and started after the site is
  // healthy. It is best-effort: nothing about it may fail or roll back a release.
  const wikiLines = (docker: string) => docker.split('\n').filter((line) => line.includes('--profile wiki'));
  it('brings the wiki up after the site is healthy, building it on a fresh base image', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const wiki = wikiLines(docker);
    expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBe(0);
    expect(wiki.some((l) => l.includes('up -d mediawiki'))).toBe(true);
    expect(result.stdout).toContain('Wiki is up');
    // Never part of the main bring-up or the image pulls.
    for (const line of docker.split('\n')) {
      if (line.includes(' up -d ') && !line.includes('--profile wiki')) expect(line).not.toContain('mediawiki');
    }
  }, 25_000);
  // The wiki container gets the two keys derived from BETTER_AUTH_SECRET, never the secret (docker-compose.yml), and
  // they must be the bytes env.php's hash_hmac() and lib/wiki/sso.server.ts derive, or every wiki sign-in breaks.
  it('hands the wiki only its derived keys, byte-identical to the site side', () => {
    const { result, dir } = fixture({ BETTER_AUTH_SECRET: '', WIKI_SECRET_KEY: '', WIKI_LOGIN_KEY: '' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const hmac = (label: string) => createHmac('sha256', 'fixture-auth-secret').update(label).digest('hex');
    const lines = readFileSync(join(dir, 'wiki-env'), 'utf8').trim().split('\n');
    expect(lines.length).toBeGreaterThan(0);
    for (const line of lines) {
      expect(line).toBe(`${hmac('rmhstudios wiki secret key v1')}|${hmac(WIKI_LOGIN_LABEL)}`);
    }
  }, 25_000);
  it('leaves the wiki alone when there is no secret to derive its keys from', () => {
    const { result, docker } = fixture(
      { BETTER_AUTH_SECRET: '', WIKI_SECRET_KEY: '', WIKI_LOGIN_KEY: '' },
      {
        beforeRun: (dir: string) =>
          writeFileSync(join(dir, '.env.production'), 'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\n'),
      },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('The wiki keys could not be derived');
    expect(wikiLines(docker).some((l) => l.includes(' up -d'))).toBe(false);
  }, 25_000);
  it('keeps a release whose wiki will not build, and says so', () => {
    const { result, docker, stateDir } = fixture({
      MOCK_WIKI_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('WARNING: the wiki did not build or start; the site deploy is unaffected.');
    expect(wikiLines(docker).some((l) => l.includes('up -d mediawiki'))).toBe(false);
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  it('keeps a release whose wiki does not come up healthy, and says so', () => {
    const { result, stateDir } = fixture({
      MOCK_WIKI_HEALTH: 'unhealthy',
      DEPLOY_WIKI_WAIT_SECONDS: '5',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain("WARNING: the wiki container is 'unhealthy' after 5s");
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  it('does not wait out a wiki container that keeps restarting', () => {
    // 120 s of waiting would blow the test's 25 s budget: the step has to give up as soon as it sees the restarts.
    const { result, stateDir } = fixture({
      MOCK_WIKI_HEALTH: 'starting',
      MOCK_WIKI_STATE: 'restarting 3',
      DEPLOY_WIKI_WAIT_SECONDS: '120',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain("WARNING: the wiki container is 'crash-looping (restarting, 3 restarts)' after 0s");
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  // The wiki image is rebuilt only when deploy/mediawiki changed since its last healthy build (the tree deploy.sh
  // records beside the journal), once a week, or when asked; otherwise the tail starts the image already on disk.
  describe('the wiki image', () => {
    const marker = (stateDir: string) => join(stateDir, '..', 'wiki-built-tree');
    // The git mock answers the HEAD commit for any revision, so the "tree" of this release is shaB.
    const built = (when?: Date) => ({
      beforeRun: (_dir: string, stateDir: string) => {
        writeFileSync(marker(stateDir), `${shaB}\n`);
        if (when) utimesSync(marker(stateDir), when, when);
      },
    });
    it('records the tree of a healthy build, then only starts the image on disk while the tree is unchanged', () => {
      const first = fixture();
      expect(first.result.status, first.result.stdout + first.result.stderr).toBe(0);
      expect(readFileSync(marker(first.stateDir), 'utf8').trim()).toBe(shaB);
      const { result, docker } = fixture({}, built());
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const wiki = wikiLines(docker);
      expect(wiki.some((l) => l.includes(' build '))).toBe(false);
      expect(wiki.some((l) => l.includes('up -d --no-build mediawiki'))).toBe(true);
      expect(result.stdout).toContain('Starting the wiki from its image');
    }, 25_000);
    it('does not record a build that did not come up healthy', () => {
      const { result, stateDir } = fixture({ MOCK_WIKI_HEALTH: 'unhealthy', DEPLOY_WIKI_WAIT_SECONDS: '5' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(existsSync(marker(stateDir))).toBe(false);
    }, 25_000);
    it.each([
      [
        'deploy/mediawiki changed',
        {},
        { beforeRun: (_d: string, s: string) => writeFileSync(marker(s), 'f'.repeat(40)) },
        'deploy/mediawiki changed since the last healthy build',
      ],
      [
        'the last build is a week old',
        {},
        built(new Date(Date.now() - 8 * 86_400_000)),
        'the last build is 8 days old',
      ],
      ['DEPLOY_WIKI_REBUILD=1', { DEPLOY_WIKI_REBUILD: '1' }, built(), 'DEPLOY_WIKI_REBUILD=1'],
    ])(
      'rebuilds it after the release is validated when %s',
      (_name, extra, options, reason) => {
        const { result, docker } = fixture(extra, options);
        expect(result.status, result.stdout + result.stderr).toBe(0);
        const wiki = wikiLines(docker);
        expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBe(0);
        expect(wiki.some((l) => l.includes('--no-build'))).toBe(false);
        expect(result.stdout).toContain(`Building and starting the wiki (best-effort; ${reason}`);
        expect(result.stdout.indexOf('recorded as a success')).toBeLessThan(
          result.stdout.indexOf('Building and starting the wiki'),
        );
      },
      25_000,
    );
    it('falls back to the build when the image on disk will not start', () => {
      const { result, docker } = fixture({ MOCK_WIKI_START_FAIL: '1' }, built());
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'The wiki did not start from the image on disk; it is rebuilt after the release is validated.',
      );
      const wiki = wikiLines(docker);
      expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBeGreaterThan(
        wiki.findIndex((l) => l.includes('--no-build')),
      );
      expect(result.stdout).toContain(
        'Building and starting the wiki (best-effort; the wiki did not start from the image on disk)',
      );
    }, 25_000);
  });
  // The wiki start, the Demucs model and the exchange's health wait run beside the bake, not after it; the prunes
  // and a wiki rebuild run after the release is recorded as a success.
  it('runs the best-effort tail beside the bake and the cleanup after validation', () => {
    const { dir, result, docker, stateDir } = fixture(
      { MOCK_BAKE_UNTIL_TAIL: '1' },
      { beforeRun: (_d, s) => writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`) },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(existsSync(join(dir, 'tail-in-bake')), 'the wiki must have started during the bake').toBe(true);
    expect(result.stdout).toContain('running in the background, niced, beside the bake');
    expect(result.stdout).toContain('Best-effort steps that ran beside the bake:');
    expect(docker.indexOf('up -d --no-build mediawiki')).toBeLessThan(docker.indexOf('image prune -f'));
    const success = result.stdout.indexOf('recorded as a success');
    expect(success).toBeGreaterThan(0);
    expect(success).toBeLessThan(result.stdout.indexOf('Pruning stopped containers'));
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
  }, 25_000);
  // The work after `validated` holds the deploy lock, and the post-deploy guard's rollback (or a newer push) waits for
  // it: so it gives way as soon as one waits, leaving the wiki rebuild and the prunes to the next deploy.
  describe('the work after validation gives way to a deploy waiting for the lock', () => {
    const waiters: ReturnType<typeof spawn>[] = [];
    afterEach(() => {
      for (const w of waiters.splice(0)) w.kill();
    });
    const waiter = () => {
      const w = spawn('sleep', ['30']);
      waiters.push(w);
      return w.pid!;
    };

    it('skips the wiki rebuild and the prunes when a rollback already waits', () => {
      const pid = waiter();
      const { result, docker, stateDir } = fixture({
        MOCK_NEWER_QUEUED: `${pid}\n${shaA}\nrollback\n9999999999\n`,
      });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
      expect(result.stdout).toContain('Not rebuilding the wiki now (no healthy wiki build is recorded)');
      expect(result.stdout).toContain(
        'Leaving the image prunes and the disk reclaim to the next deploy: a rollback or a newer deploy is waiting',
      );
      expect(docker).not.toContain('build --pull');
      expect(docker).not.toContain('image prune');
      expect(docker).not.toContain('container prune');
    }, 25_000);

    it('stops a wiki build under way when a deploy queues during it', () => {
      const pid = waiter();
      const started = Date.now();
      const { result, docker } = fixture({ MOCK_WIKI_BUILD_WAITER: `${pid}\\n${shaC}\\npush\\n9999999999\\n` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      // The build would have taken a minute.
      expect(Date.now() - started).toBeLessThan(18_000);
      expect(docker).toContain('build --pull mediawiki');
      expect(result.stdout).toContain('The wiki build was stopped (a rollback or a newer deploy is waiting');
      expect(docker).not.toContain('--profile wiki up -d mediawiki');
      expect(docker).not.toContain('image prune');
    }, 25_000);

    it('still prunes when the queue names a request that is no longer running', () => {
      const { result, docker } = fixture({ MOCK_NEWER_QUEUED: `999999999\n${shaC}\npush\n9999999999\n` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(docker).toContain('image prune -f');
      expect(docker).toContain('build --pull mediawiki');
    }, 25_000);
  });
  // The success notifications go out the moment the release is recorded as a success, not after the work that
  // follows it (a wiki rebuild, the prunes): a deploy killed during that work has still reported. The card goes from a
  // background job, with a copy of the log up to that moment; the on-call resolves go inline, under the lock, so they
  // can never land after a queued next deploy's own failure alert and clear it.
  it.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'sends the success notifications before the work after validation, the on-call resolves under the lock',
    async () => {
      const { dir, result } = fixture(
        {
          MOCK_NOTIFY_PROBE: '1',
          MOCK_PRUNE_WAITS_FOR_CARD: '1',
          DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
          DEPLOY_DISCORD_MSG_ID: '123456789',
        },
        {
          realFlock: true,
          beforeRun: (d) =>
            writeFileSync(
              join(d, 'deploy/oncall-send.sh'),
              `#!/bin/bash
if flock -n "$DEPLOY_LOCKFILE" true; then lock=lock-free; else lock=lock-held; fi
if grep -q 'image prune' "$MOCK_ROOT/docker.log"; then when=after-prune; else when=before-prune; fi
echo "$1 $2 $3 $lock $when" >> "$MOCK_ROOT/oncall.log"
`,
            ),
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Sending the success card in the background');
      // The prune waited for the card: it went out while the work after validation was still running.
      expect(existsSync(join(dir, 'card-before-prune')), 'the card must go out before the prunes end').toBe(true);
      const probe = await settled(join(dir, 'notify-probe'), (text) => text.includes('log-'));
      expect(probe.trim()).toBe('log-attached');
      const notifyLog = await settled(join(dir, '.deploy/notify.log'));
      expect(notifyLog).toContain('success card for');
      expect(readFileSync(join(dir, 'oncall.log'), 'utf8').trim().split('\n')).toEqual(
        ['D01', 'D02', 'D03', 'D04'].map((id) => `alert resolved ${id} lock-held before-prune`),
      );
    },
    25_000,
  );
  // Every journal write goes through node. Without it the release used to die
  // part-way through with only "node: command not found" in the listener log.
  it.skipIf(process.platform === 'win32')('refuses to start when node is not on PATH', () => {
    const empty = mkdtempSync(join(tmpdir(), 'rmh-deploy-nonode-'));
    dirs.push(empty);
    const result = spawnSync('/bin/bash', [resolve('deploy.sh'), 'production', shaB], {
      env: {
        PATH: empty,
      },
      encoding: 'utf8',
      timeout: 10_000,
    });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('node is not on PATH');
  });
  // Needs the real flock(1): a detached child that inherits the lock descriptor
  // keeps the lock after the deploy exits, so the next push queued behind it.
  it.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'releases the deployment lock when it hands off to the post-deploy guard',
    async () => {
      const { dir, result } = fixture(
        {
          POST_DEPLOY_GUARD: '1',
        },
        {
          realFlock: true,
        },
      );
      const pidFile = join(dir, 'guard.pid');
      try {
        expect(result.status, result.stdout + result.stderr).toBe(0);
        // The guard is launched in the background and deploy.sh exits straight
        // away, so on a loaded runner it may not have written its pid yet.
        for (let i = 0; i < 250 && !existsSync(pidFile); i++) await new Promise((done) => setTimeout(done, 20));
        expect(existsSync(pidFile), 'the guard must have been started').toBe(true);
        const next = spawnSync('flock', ['-n', join(dir, 'lock'), 'true']);
        expect(next.status, 'a following deploy must be able to take the lock').toBe(0);
      } finally {
        if (existsSync(pidFile)) {
          try {
            process.kill(Number(readFileSync(pidFile, 'utf8')));
          } catch {
            /* already gone */
          }
        }
      }
    },
    25_000,
  );
  // The journal times each step, so a slow migrate or health stage can be attributed without webhook.log.
  it('journals the time of each step before the result', () => {
    const { result, stateDir } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const steps: { name: string; seconds: number }[] = readState(stateDir, 'release-candidate')?.steps ?? [];
    const names = steps.map((s) => s.name);
    for (const name of ['fetch-code', 'pull-images', 'migration-check', 'pool-sizing', 'services-up', 'health-join'])
      expect(names).toContain(name);
    for (const step of steps) expect(Number.isInteger(step.seconds)).toBe(true);
  }, 25_000);
  // One node start for all of them, just before the result, instead of one read-modify-write (two fsyncs) per step on
  // the path to `validated`.
  it.skipIf(process.platform === 'win32')('journals every step in one write before the result', () => {
    const { dir, result, stateDir } = fixture(
      {},
      {
        beforeRun: (d) =>
          writeFileSync(
            join(d, 'bin/node'),
            `#!/bin/bash\nprintf '%s\\n' "$*" >> "$MOCK_ROOT/node.log"\nexec ${quote(process.execPath)} "$@"\n`,
            { mode: 0o755 },
          ),
      },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const calls = readFileSync(join(dir, 'node.log'), 'utf8').split('\n');
    expect(calls.filter((c) => /release-state\.mjs step /.test(c))).toEqual([]);
    expect(calls.filter((c) => /release-state\.mjs steps /.test(c))).toHaveLength(1);
    const state = readState(stateDir, 'release-candidate');
    const names = (state?.steps ?? []).map((s: { name: string }) => s.name);
    expect(names).toContain('fetch-code');
    expect(names).toContain('health-join');
    // Each step keeps the time it ended, not the time of the write.
    const at = (state?.steps ?? []).map((s: { at: number }) => s.at);
    expect(at).toEqual([...at].sort((a, b) => a - b));
    const validated = state?.events.find((e: { phase: string }) => e.phase === 'validated')?.at;
    for (const t of at) expect(t).toBeLessThanOrEqual(validated);
  }, 25_000);
  it('journals the steps of a release that fails', () => {
    const { result, stateDir } = fixture({ MOCK_MIGRATION_FAIL: '1' });
    expect(result.status).not.toBe(0);
    const state = readState(stateDir, 'release-candidate');
    expect(state?.phase).toBe('fail');
    expect((state?.steps ?? []).map((s: { name: string }) => s.name)).toContain('fetch-code');
  }, 25_000);
  it('assigns a valid release identity to a manual deployment', () => {
    const { result, stateDir } = fixture({
      DEPLOY_RELEASE_ID: '',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.id).toMatch(/^release-\d+-\d+$/);
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  it('rolls back a worker that is still crash-looping after the second look', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      MOCK_LATE_GROWS: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('watching 1s more before deciding on a rollback');
    expect(result.stdout).toContain('Still failing after the second look');
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaA);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  // The best-effort tail must never hold up a rollback: here it waits (up to 10 minutes) for a wiki stuck at
  // 'starting', and the non-web rollback asks it to stop instead of waiting that out.
  it('does not wait out the best-effort tail before rolling the non-web services back', () => {
    const started = Date.now();
    const { result, stateDir } = fixture(
      {
        MOCK_LATE_FAILURE: '1',
        MOCK_LATE_RESTARTS: '2',
        MOCK_LATE_GROWS: '1',
        HEALTH_RECHECK_SECONDS: '1',
        MOCK_WIKI_HEALTH: 'starting',
        DEPLOY_WIKI_WAIT_SECONDS: '600',
      },
      { beforeRun: (_d, s) => writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`) },
    );
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(Date.now() - started).toBeLessThan(18_000);
    expect(result.stdout).toContain('Stopping the best-effort steps (rolling the non-web services back)');
    expect(result.stdout).toContain('not waited for: rolling the non-web services back');
    expect(result.stdout.indexOf('Stopping the best-effort steps')).toBeLessThan(
      result.stdout.indexOf('Rolling back non-web services'),
    );
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  // Nor an early exit, which holds the deploy lock until cleanup ends: a bake that rolled back kills a stalled Demucs
  // model download (it used to be waited for, up to about an hour) and skips the steps after it.
  it.skipIf(process.platform === 'win32')(
    'kills a stalled Demucs download when the deploy exits early, and skips the rest of the tail',
    () => {
      const started = Date.now();
      const { dir, result } = fixture(
        {
          MOCK_BAKE_UNTIL_TAIL: '1',
          MOCK_SWAP_EXIT: '3',
          CURL_BIN: 'stalled-curl',
          DEMUCS_MODEL_DIR: 'models',
          DEMUCS_MODEL_BYTES: '10',
        },
        {
          env: 'RMX_INTERNAL_SECRET=fixture\n',
          beforeRun: (d, s) => {
            writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`);
            copyFileSync(resolve('deploy/ensure-demucs-model.sh'), join(d, 'deploy/ensure-demucs-model.sh'));
            // A download that never ends. Its start is recorded, so the hotswap can end the bake only once it runs.
            writeFileSync(join(d, 'bin/stalled-curl'), `#!/bin/bash\ntouch "$MOCK_ROOT/download-started"\nexec sleep 60\n`, {
              mode: 0o755,
            });
            writeFileSync(
              join(d, 'deploy/hotswap-web.sh'),
              readFileSync(join(d, 'deploy/hotswap-web.sh'), 'utf8').replace(
                'echo swap >>',
                'for _ in $(seq 1 500); do [ -f "$MOCK_ROOT/download-started" ] && break; sleep 0.02; done\necho swap >>',
              ),
            );
          },
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(Date.now() - started).toBeLessThan(18_000);
      expect(existsSync(join(dir, 'download-started')), 'the download must have started').toBe(true);
      expect(result.stdout).toContain('Stopping the best-effort steps (the deploy is exiting (exit 1))');
      expect(result.stdout).toContain('Stopping the Demucs model check: the deploy is exiting');
      expect(result.stdout).toContain('the Demucs model download failed');
      expect(result.stdout).toContain('Skipped the exchange check: the deploy is exiting');
      expect(readdirSync(join(dir, 'models')).filter((f) => f.endsWith('.part'))).toEqual([]);
    },
    25_000,
  );
  // A worker that restarted twice and then settled is a busy host, not a bad release: the first wave fails it,
  // the second look (a fresh baseline, then a quiet window) forgives it, and nothing is rolled back.
  it('forgives a worker that flapped and then settled: no rollback after the second look', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('health checks failed for:');
    expect(result.stdout).toContain('Recovered:');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // The second look used to start after the bake and add its 90 s to the release. It now starts as soon as the first
  // wave fails, in the background job, and is over before the bake ends; after the bake only the re-probe runs.
  it('gives a first wave that failed its second look during the bake, and forgives what settled', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_FLAP_UNTIL: '6',
      MOCK_BAKE_UNTIL_SECOND_LOOK: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(existsSync(join(dir, 'second-look-in-bake'))).toBe(true);
    expect(result.stdout).toContain('watching 1s more, during the web bake, before deciding on a rollback');
    // Why each worker failed the first wave: its baseline and what it is now.
    expect(result.stdout + result.stderr).toContain("health: jobs failed: baseline 'true 1', now 'true 4'");
    expect(result.stdout).toContain('Recovered: jobs ladder-worker medschools-worker answered the second look');
    // No second look of its own after the bake.
    expect(result.stdout).not.toContain('watching 1s more before deciding');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    const steps = (readState(stateDir, 'release-candidate')?.steps ?? []).map((s: { name: string }) => s.name);
    expect(steps).toEqual(expect.arrayContaining(['health-first-wave', 'health-second-look', 'health-join']));
  }, 25_000);
  it('rolls back after the bake, without looking again, when the second look during the bake still fails', () => {
    const { result, stateDir } = fixture({
      MOCK_FLAP_UNTIL: '1000',
      MOCK_BAKE_UNTIL_SECOND_LOOK: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Still failing after the second look: jobs ladder-worker medschools-worker');
    expect(result.stdout).not.toContain('watching 1s more before deciding');
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  it('HEALTH_RECHECK_SECONDS=0 rolls back on the first failed wave, as before', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      HEALTH_RECHECK_SECONDS: '0',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  it('tolerates ONE worker restart that left it running: warns, does not roll back', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(result.stdout + result.stderr).toContain('restarted 1x during the deploy window');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  it('WORKER_RESTARTS_TOLERATED=0 restores the strict rule: one restart rolls back', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '1',
      WORKER_RESTARTS_TOLERATED: '0',
      HEALTH_RECHECK_SECONDS: '0',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  it('preserves the approved SHA through a script self-update while main advances', () => {
    const { result, stateDir, docker } = fixture({
      MOCK_SELF_UPDATE: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-app:${shaB}`);
    expect(docker).not.toContain(`:${shaC}`);
  }, 25_000);
  it('does not mark a partially failed migration rolled back or move traffic', () => {
    const { dir, result, stateDir, docker } = fixture({
      MOCK_MIGRATION_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).not.toContain('resolve --rolled-back');
    expect(result.stdout).toContain('P3009');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
    // One attempt: a migration failure is never retried.
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(1);
    expect(result.stdout).toContain('ERROR: Database migration failed.');
  }, 25_000);
  // One `migrate deploy` container per attempt, never a `migrate status` first.
  it('migrates with a single migrate deploy container', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('migrate status');
    const deploys = docker.split('\n').filter((l) => l.includes('migrate deploy'));
    expect(deploys).toHaveLength(1);
    expect(deploys[0]).toContain('PGOPTIONS=-c lock_timeout=5s -c statement_timeout=0');
    expect(result.stdout).toContain('No pending migrations to apply.');
  }, 25_000);
  it('retries migrate deploy while the database cannot be reached, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_UNREACHABLE: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('Database not reachable yet, retrying in 0s... (2/10)');
  }, 25_000);
  it('fails the release as "database not reachable" when it never answers', () => {
    const { dir, result, stateDir, docker } = fixture({
      MOCK_MIGRATE_UNREACHABLE: 'always',
      MIGRATION_RETRIES: '3',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('ERROR: Database not reachable after 3 attempts.');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
  }, 25_000);
  // A container that never started ran nothing: retried, as the old `migrate status` loop retried it, and reported
  // as what it was, never as a migration failure that sends the operator to the recovery runbook.
  it('retries a migrate deploy container that did not start, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_NOSTART: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('The migration container did not start (no output from Prisma), retrying in 0s... (1/10)');
    expect(result.stdout).toContain('context deadline exceeded');
    expect(result.stdout).not.toContain('Database migration failed');
  }, 25_000);
  // Empty output is `no-prisma` too; the retry and the final report must survive it under `set -euo pipefail`.
  it('retries a migrate container killed before it printed anything, then migrates', () => {
    const { result, docker } = fixture({
      MOCK_MIGRATE_NOSTART: '2',
      MOCK_MIGRATE_SILENT: '1',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('The migration container did not start (no output from Prisma), retrying in 0s... (2/10)');
  }, 25_000);
  it('reports a migrate container that never printed anything as "did not start"', () => {
    const { result, stateDir } = fixture({
      MOCK_MIGRATE_NOSTART: 'always',
      MOCK_MIGRATE_SILENT: '1',
      MIGRATION_RETRIES: '2',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(result.stdout).toContain('ERROR: The migration container did not start after 2 attempts');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
  }, 25_000);
  it('fails the release as "migration container did not start" when it never starts', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_MIGRATE_NOSTART: 'always',
      MIGRATION_RETRIES: '3',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(result.stdout).toContain('ERROR: The migration container did not start after 3 attempts');
    expect(result.stdout).not.toContain('Database migration failed');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
  }, 25_000);
  it('fails closed when the approved commit cannot be fetched', () => {
    const { result, stateDir, docker } = fixture({
      MOCK_UNREACHABLE: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).not.toContain('pull ');
    expect(result.stdout).toContain('Cannot fetch the approved SHA');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  describe('skipping the migration check when no migration changed', () => {
    const reached = 'db-budget: max_connections=200 (usable 197), fleet peak at configured pools=150';
    const ran = (docker: string) => docker.includes('migrate deploy');

    it('skips migrate deploy when prisma/migrations is unchanged and the pool sizing reached the DB', () => {
      const { result, docker, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'Skipping prisma migrate deploy: nothing under prisma/migrations changed since the last successful release',
      );
      expect(ran(docker)).toBe(false);
      expect(docker).not.toContain('migrate deploy');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);

    it('runs the full check after all when the pool sizing could not reach the database, before any service starts', () => {
      const { result, docker } = fixture({ MOCK_MIGRATIONS_DIFF: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('did not reach the database; running the full migration check after all');
      expect(docker.indexOf('db-connection-budget')).toBeLessThan(docker.indexOf('migrate deploy'));
      expect(docker.indexOf('migrate deploy')).toBeLessThan(docker.indexOf(' up -d '));
    }, 25_000);

    it('fails the release, unchanged, when that late check finds the migration state broken', () => {
      const { dir, result, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_MIGRATION_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
      expect(existsSync(join(dir, 'swaps'))).toBe(false);
    }, 25_000);

    it('runs the check when migrations changed, or on DEPLOY_FORCE_MIGRATE_CHECK=1', () => {
      expect(ran(fixture({ MOCK_DB_BUDGET: reached }).docker)).toBe(true);
      const forced = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached, DEPLOY_FORCE_MIGRATE_CHECK: '1' });
      expect(forced.result.stdout).toContain('Running the migration check: DEPLOY_FORCE_MIGRATE_CHECK=1');
      expect(ran(forced.docker)).toBe(true);
    }, 40_000);

    it('runs the check when a later release reached the migrate stage and failed', () => {
      const { result, docker } = fixture(
        { MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached },
        {
          beforeRun: (_dir, stateDir) => {
            for (const phase of ['queued', 'lock-acquired', 'migrate', 'fail'])
              recordRelease(stateDir, 'release-broken', shaC, phase);
          },
        },
      );
      expect(result.stdout).toContain('(release-broken fail) is not the last successful one');
      expect(ran(docker)).toBe(true);
    }, 25_000);
  });

  // Step 3b used to start a throwaway container from the new image just to read max_connections: 33-36 s mid-deploy.
  describe('sizing the DB pools in the live web container', () => {
    const reached = 'db-budget: max_connections=100 (usable 97), fleet peak at configured pools=171';
    const shrink = `${reached}\ndb-budget: DATABASE_POOL_SIZE 20 -> 9\nPOOL:DATABASE_POOL_SIZE=9`;
    const live = 'true 2099-01-01T00:00:00.123456789Z';
    const throwaway = (docker: string) =>
      docker.includes('run --rm --no-deps -T web node scripts/db-connection-budget.mjs');
    const exec = (docker: string) => docker.split('\n').find((l) => l.startsWith('exec -i ')) ?? '';

    it('asks the live container during the pull, with this release’s script and compose’s pool variables', () => {
      const { dir, result, docker } = fixture(
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: shrink, MOCK_MIGRATIONS_DIFF: '0' },
        { env: 'DATABASE_POOL_SIZE=20\nWEB_WORKERS=3\nAUTH_DB_POOL_SIZE=2\n' },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(throwaway(docker)).toBe(false);
      const line = exec(docker);
      expect(line).toContain('-w /app');
      expect(line).toContain(
        '-e DATABASE_POOL_SIZE=20 -e NITRO_CLUSTER_WORKERS=3 -e SERVER_DB_POOL_SIZE= -e AUTH_DB_POOL_SIZE=2',
      );
      expect(line).toMatch(/ rmhstudios-prod-web-blue node --input-type=module -$/);
      // Started with the pull, answered before the services start; its shrunk pool reaches the bring-up.
      expect(result.stdout.indexOf('Asking the live web container rmhstudios-prod-web-blue')).toBeLessThan(
        result.stdout.indexOf('Pulling images from GHCR'),
      );
      expect(docker.indexOf('exec -i ')).toBeLessThan(docker.indexOf(' up -d '));
      expect(readFileSync(join(dir, 'live-budget-script'), 'utf8')).toBe(
        readFileSync(resolve('scripts/db-connection-budget.mjs'), 'utf8'),
      );
      expect(readFileSync(join(dir, 'up-pool'), 'utf8').trim()).toBe('9');
      // It also proves the database reachable, so the skipped migration check stays skipped.
      expect(docker).not.toContain('migrate deploy');
      expect(result.stdout).toContain('The live web container rmhstudios-prod-web-blue answered in');
    }, 25_000);

    it('asks the green container when Apache routes to the green port', () => {
      const { result, docker } = fixture(
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: reached },
        { beforeRun: (dir) => writeFileSync(join(dir, 'active.conf'), 'Define WEB_UPSTREAM_PORT 7015\n') },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(exec(docker)).toContain(' rmhstudios-prod-web-green node');
    }, 25_000);

    it.each([
      ['there is no live container', {}, 'no running live web container (rmhstudios-prod-web-blue)'],
      [
        'the env file changed after it was created',
        { MOCK_LIVE_WEB: 'true 2000-01-01T00:00:00Z' },
        '.env.production changed after rmhstudios-prod-web-blue was created',
      ],
      [
        'its DATABASE_URL is not the env file\u2019s (an env edit, then a restart that kept the old environment)',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: reached, MOCK_LIVE_ENV: 'DATABASE_URL=postgresql://old:secret@olddb:5432/rmh' },
        'rmhstudios-prod-web-blue holds database settings that differ from .env.production',
      ],
      [
        'it still has a DATABASE_DIRECT_URL the env file dropped',
        {
          MOCK_LIVE_WEB: live,
          MOCK_LIVE_BUDGET: reached,
          MOCK_LIVE_ENV:
            'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\nDATABASE_DIRECT_URL=postgresql://old:secret@olddb:5432/rmh',
        },
        'holds database settings that differ',
      ],
      [
        'the exec fails',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_EXIT: '1', MOCK_LIVE_BUDGET: reached },
        'did not answer usably (exit 1',
      ],
      [
        'it could not read the server',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: 'db-budget: WARNING could not read max_connections (x)' },
        'did not answer usably (exit 0',
      ],
      [
        'it is turned off',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: reached, DEPLOY_POOL_PLAN_LIVE: '0' },
        'DEPLOY_POOL_PLAN_LIVE=0',
      ],
    ])(
      'falls back to a throwaway container when %s',
      (_why, extra: Record<string, string>, reason) => {
        const { result, docker } = fixture({ ...extra, MOCK_DB_BUDGET: reached, MOCK_MIGRATIONS_DIFF: '0' });
        expect(result.status, result.stdout + result.stderr).toBe(0);
        const line = result.stdout
          .split('\n')
          .find((l) => l.includes('Asking a throwaway container from the new image: '));
        expect(line).toContain(reason);
        expect(throwaway(docker)).toBe(true);
        // The throwaway container's answer is the reachability proof, as before.
        expect(docker).not.toContain('migrate deploy');
        // The database settings it compared are never printed.
        expect(result.stdout).not.toContain('secret');
      },
      25_000,
    );

    // A container's environment, networks and extra hosts are fixed when it is created by the web service of
    // docker-compose.yml (hotswap-web.sh's `compose run`): a release that changes either file gets the throwaway
    // container from the new image and the new compose file, which is then the reachability proof.
    it.each(['docker-compose.yml', 'deploy/hotswap-web.sh'])(
      'falls back to a throwaway container when %s changed after the live container was created',
      (file) => {
        const created = new Date('2020-01-01T00:00:00Z');
        const older = new Date('2019-01-01T00:00:00Z');
        const { result, docker } = fixture(
          {
            MOCK_LIVE_WEB: `true ${created.toISOString()}`,
            MOCK_LIVE_BUDGET: reached,
            MOCK_DB_BUDGET: reached,
            MOCK_MIGRATIONS_DIFF: '0',
          },
          {
            beforeRun: (dir) => {
              for (const f of ['.env.production', 'docker-compose.yml', 'deploy/hotswap-web.sh'])
                if (f !== file) utimesSync(join(dir, f), older, older);
            },
          },
        );
        expect(result.status, result.stdout + result.stderr).toBe(0);
        expect(result.stdout).toContain(`${file} changed after rmhstudios-prod-web-blue was created`);
        expect(throwaway(docker)).toBe(true);
        expect(exec(docker)).toBe('');
      },
      25_000,
    );

    it('asks a live container created after every file it depends on, whenever it last started', () => {
      const created = new Date('2020-01-01T00:00:00Z');
      const older = new Date('2019-01-01T00:00:00Z');
      const { result, docker } = fixture(
        { MOCK_LIVE_WEB: `true ${created.toISOString()}`, MOCK_LIVE_BUDGET: reached, MOCK_MIGRATIONS_DIFF: '0' },
        {
          beforeRun: (dir) => {
            for (const f of ['.env.production', 'docker-compose.yml', 'deploy/hotswap-web.sh'])
              utimesSync(join(dir, f), older, older);
          },
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(throwaway(docker)).toBe(false);
      expect(exec(docker)).toContain('rmhstudios-prod-web-blue');
    }, 25_000);
  });

  describe('prefetched images', () => {
    const own = 'a1b2c3d4e5f6';
    const digest = (hex12: string) => `sha256:${hex12}${'0'.repeat(52)}`;
    const now = Math.floor(Date.now() / 1000);
    const env = {
      DEPLOY_RELEASE_ID: 'release-500-1',
      RELEASE_EXPECT_WEB_DIGEST: digest(own),
      RELEASE_EXPECT_FULL_DIGEST: digest('0f0f0f0f0f0f'),
    };
    const images = {
      'rmhstudios-app': [
        `latest sha256:live`,
        `prefetch-500-${now}-${own} sha256:own`,
        `prefetch-400-${now}-cccccccccccc sha256:older`,
        `prefetch-600-${now}-dddddddddddd sha256:newer`,
        `prefetch-0-${now - 3 * 3600}-eeeeeeeeeeee sha256:expired`,
        // Pull requests' prefetches (candidate-image.yml): the merged one this release ships, another open one, and
        // one whose pull request never merged.
        `prefetch-pr7-${now}-0f0f0f0f0f0f sha256:merged`,
        `prefetch-pr8-${now}-bbbbbbbbbbbb sha256:open`,
        `prefetch-pr9-${now - 3 * 3600}-999999999999 sha256:abandoned`,
        `prefetch-0-${now}-ffffffffffff sha256:fresh`,
      ].join('\n'),
      // A prefetch tag on a local repository is never a rollback image (prune_rollback_images).
      'rmhstudios-prod-app': [
        'latest 2026-12-08',
        'prefetch-1-2-aaaaaaaaaaaa 2026-12-08',
        'abc 2026-12-07',
        'def 2026-12-06',
        'ghi 2026-12-05',
      ].join('\n'),
    };
    const rmis = (docker: string) => docker.split('\n').filter((line) => line.startsWith('rmi '));

    it("drops consumed, superseded and expired prefetch tags, keeps a newer release's, and needs no pull reserve", () => {
      const { result, docker } = fixture(
        { ...env, DEPLOY_PULL_RESERVE_GB: '6', MOCK_ON_DISK: 'all' },
        { images, fakeDisk: false },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain("This release's images are already on disk (prefetched by digest)");
      // Nothing to pull: both are on disk by their approved digests.
      expect(pulls(docker)).toEqual([]);
      expect(result.stdout).toContain(`ghcr.io/stickms/rmhstudios-app@${digest(own)} is already on disk`);
      expect(docker).toContain(
        `tag ghcr.io/stickms/rmhstudios-app@${digest(own)} ghcr.io/stickms/rmhstudios-app:${shaB}`,
      );
      const removed = rmis(docker).join('\n');
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-${now}-${own}`);
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-400-${now}-cccccccccccc`);
      expect(removed).toContain('-eeeeeeeeeeee');
      expect(removed).not.toContain('-dddddddddddd');
      expect(removed).not.toContain('-ffffffffffff');
      // A pull request's prefetch goes once a release shipped its images, or when it expires; never for a run id.
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-pr7-${now}-0f0f0f0f0f0f`);
      expect(removed).toContain('-999999999999');
      expect(removed).not.toContain('prefetch-pr8-');
      // This release's own prefetch tag goes only after its :latest tag points at the image.
      expect(docker.indexOf(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-`)).toBeGreaterThan(
        docker.indexOf('rmhstudios-prod-app:latest'),
      );
      // The rollback trim after the release keeps two and counts SHA tags only: `ghi` is the one beyond them, and the
      // prefetch tag is not counted.
      expect(removed).toContain('rmi rmhstudios-prod-app:ghi');
      expect(removed).not.toContain('rmhstudios-prod-app:abc');
      expect(removed).not.toContain('rmhstudios-prod-app:def');
      expect(removed).not.toContain('rmhstudios-prod-app:prefetch');
    }, 25_000);

    it('pulls only the image that is not on disk by its digest', () => {
      const { result, docker } = fixture({ ...env, MOCK_ON_DISK: `ghcr.io/stickms/rmhstudios-app@${digest(own)}` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(pulls(docker)).toEqual([`pull ghcr.io/stickms/rmhstudios-app-full@${digest('0f0f0f0f0f0f')}`]);
    }, 25_000);
  });

  // The routine cleanup's `rmi` of an old rollback image used to run before every pull, on the disk it extracts onto.
  describe('the routine disk cleanup', () => {
    const before = (docker: string, what: string) => docker.indexOf(what) < docker.indexOf('pull ');
    it('waits until after the release when there is room to pull', () => {
      const { result, docker } = fixture(
        {},
        { images: { 'rmhstudios-prod-app': 'abc 2026-12-07\ndef 2026-12-06\nghi 2026-12-05' } },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(docker).toContain('container prune -f');
      expect(before(docker, 'container prune -f')).toBe(false);
      expect(before(docker, 'rmi ')).toBe(false);
      expect(before(docker, 'builder prune')).toBe(false);
      expect(docker).toContain('rmi rmhstudios-prod-app:ghi');
      expect(docker).not.toContain('rmi rmhstudios-prod-app:def');
      expect(result.stdout).toContain('Disk healthy (the routine cleanup runs after the release, step 6).');
    }, 25_000);
    it('runs before the pull, ahead of the hard ladder, when the disk is short', () => {
      const { result, docker } = fixture({ DEPLOY_PULL_RESERVE_GB: '6', DEPLOY_HEADROOM_GB: '2' }, { fakeDisk: true });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('under the 8G the pull needs — running the routine cleanup first.');
      expect(before(docker, 'builder prune -f --filter')).toBe(true);
      expect(docker.indexOf('builder prune -f --filter')).toBeLessThan(docker.indexOf('builder prune -af'));
    }, 25_000);
  });

  it('gives the hotswap the queue file, its PID and the commit it shipped, and records a bake cut short', async () => {
    const { dir, result, stateDir } = fixture({
      MOCK_BAKE_CUT: '1',
      DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
      DEPLOY_DISCORD_MSG_ID: '123456789',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const [queue, pid, holderSha] = readFileSync(join(dir, 'hotswap-env'), 'utf8').trim().split('|');
    expect(queue).toBe(posix(join(dir, 'queue')));
    expect(pid).toMatch(/^\d+$/);
    // The HEAD it reset to: bake_newer_release_waiting cuts the bake only for a push that descends from it.
    expect(holderSha).toBe(shaB);
    expect(readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase)).toContain(
      'bake-cut-short',
    );
    // The success card goes out from a background job after deploy.sh exits.
    const discord = (await settled(join(dir, 'discord.log'), (text) => text.includes('deploy succeeded')))
      .trim()
      .split('\n');
    // The final card keeps the note on the bake line after the stage moved on.
    expect(discord.at(-1)).toContain(
      'Smoke test + bake (bake cut short at 2m 10s: a newer release is waiting (7/7 probes ok))',
    );
    expect(discord.at(-1)).toContain('deploy succeeded');
  }, 25_000);

  // HOST-2: the hotswap runs in two halves (prepare in the background after the pool sizing, flip at step 4b), and the
  // release is validated at the smoke gate while the bake runs on under the lock.
  describe('the web swap: prepared early, validated at the smoke gate', () => {
    const oncallLog = (d: string) => {
      writeFileSync(join(d, 'deploy/oncall-send.sh'), '#!/bin/bash\necho "$1 $2 $3" >> "$MOCK_ROOT/oncall.log"\n');
    };
    const lines = (dir: string, name: string) =>
      existsSync(join(dir, name)) ? readFileSync(join(dir, name), 'utf8').trim().split('\n').filter(Boolean) : [];
    // The success notifications write .deploy/notify.log: the bake below lasts until then.
    const untilValidated = { MOCK_GATE: '1', MOCK_BAKE_UNTIL: '.deploy/notify.log' };

    it('prepares the new web in the background after the pool sizing, then flips the prepared container', () => {
      const { dir, result } = fixture();
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(lines(dir, 'prepares')).toHaveLength(1);
      expect(lines(dir, 'flips')).toEqual(['flip']);
      expect(lines(dir, 'discards')).toEqual([]);
      expect(result.stdout).toContain('Prepared rmhstudios-prod-web-green on 7015 (mock).');
      // After the pool sizing (the fitted pools) and before the other services start.
      const prepared = result.stdout.indexOf('Preparing the new web container in the background');
      expect(prepared).toBeGreaterThan(result.stdout.indexOf('Fitting DB pools'));
      expect(prepared).toBeLessThan(result.stdout.indexOf('Starting containers (all services except web)'));
    }, 25_000);

    it('DEPLOY_WEB_PREPARE_EARLY=0 prepares and flips in one go at the swap, as before', () => {
      const { dir, result } = fixture({ DEPLOY_WEB_PREPARE_EARLY: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(lines(dir, 'prepares')).toEqual([]);
      expect(lines(dir, 'flips')).toEqual(['all']);
    }, 25_000);

    it('fails the release as a failed hotswap, with no traffic moved, when the prepare fails', () => {
      const { dir, result, stateDir } = fixture({ MOCK_PREPARE_EXIT: '1' });
      expect(result.status).toBe(1);
      expect(result.stdout).toContain('the new web container did not get ready');
      expect(existsSync(join(dir, 'swaps')), 'no flip after a failed prepare').toBe(false);
      expect(lines(dir, 'flips')).toEqual([]);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    }, 25_000);

    it('waits for a prepare stopped in the middle of a command to end before it discards', () => {
      const { dir, result } = fixture({ MOCK_PREPARE_INFLIGHT: '1', MOCK_UP_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(lines(dir, 'discards')).toEqual(['discard']);
      // The prepare handled the TERM (after its command returned, as a \`compose run\` would) before the discard ran.
      expect(existsSync(join(dir, 'prepare-stopped')), result.stdout).toBe(true);
      const stopped = Number(readFileSync(join(dir, 'prepare-stopped'), 'utf8'));
      expect(stopped).toBeLessThanOrEqual(Number(readFileSync(join(dir, 'discard-at'), 'utf8')));
    }, 25_000);

    it('reports a flip whose revert Apache did not confirm as a failed rollback, paging D01', () => {
      const { dir, result, stateDir } = fixture({ MOCK_FLIP_UNPROVEN: '1' }, { beforeRun: oncallLog });
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('the web flip did not land, and Apache did not confirm the revert');
      expect(result.stdout).not.toContain('failed its smoke test / bake');
      expect(lines(dir, 'oncall.log')).toContain('alert firing D01');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    }, 25_000);

    it('removes the prepared container when the deploy ends before its flip', () => {
      const { dir, result, stateDir } = fixture({ MOCK_PREPARE_HOLD: '1', MOCK_UP_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(lines(dir, 'flips')).toEqual([]);
      expect(lines(dir, 'discards')).toEqual(['discard']);
      expect(result.stdout).toContain('Discarding the prepared web container');
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    }, 25_000);

    it('records the release validated and successful at the smoke gate, before the bake ends', () => {
      const { dir, result, stateDir } = fixture(untilValidated);
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const atBakeEnd = JSON.parse(readFileSync(join(dir, 'journal-at-bake-end'), 'utf8'));
      expect(atBakeEnd.phase).toBe('success');
      expect(atBakeEnd.events.map((e: { phase: string }) => e.phase)).toContain('validated');
      expect(result.stdout).toContain('Smoke gate passed; the bake goes on while the health checks finish');
      // The work after validation (the prunes) waits for the bake: the stopped old container is its rollback target.
      expect(result.stdout.indexOf('Bake passed after validation.')).toBeGreaterThan(-1);
      expect(result.stdout.indexOf('Bake passed after validation.')).toBeLessThan(
        result.stdout.indexOf('=== Deployment complete'),
      );
      expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
      // CI waits for the bake that outlived the success: running then, passed now.
      expect(atBakeEnd.bake).toBe('running');
      expect(readState(stateDir, 'release-candidate')?.bake).toBe('passed');
    }, 25_000);

    it('DEPLOY_ASYNC_BAKE=0 ends the bake before the release is validated, as before', () => {
      const { dir, result, stateDir } = fixture({ MOCK_GATE: '1', DEPLOY_ASYNC_BAKE: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const atBakeEnd = JSON.parse(readFileSync(join(dir, 'journal-at-bake-end'), 'utf8'));
      expect(atBakeEnd.phase).not.toBe('success');
      expect(atBakeEnd.events.map((e: { phase: string }) => e.phase)).not.toContain('validated');
      expect(result.stdout).not.toContain('Bake passed after validation.');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
    }, 25_000);

    it('reports a bake rollback after validated as bake-rolledback, pages D02 and fails the deploy', async () => {
      const { dir, result, stateDir } = fixture(
        {
          ...untilValidated,
          MOCK_SWAP_EXIT: '3',
          DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
          DEPLOY_DISCORD_MSG_ID: '123456789',
        },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('failed its bake after the release was validated — AUTO-ROLLED BACK');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('bake-rolledback');
      const phases: string[] = candidate?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases.indexOf('success')).toBeLessThan(phases.indexOf('bake-rolledback'));
      expect(phases.filter((p) => p === 'bake-rolledback')).toHaveLength(1);
      // Traffic and the last good release are the previous ones again.
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
      expect(readState(stateDir, 'last-successful')?.sha).not.toBe(shaB);
      const oncall = lines(dir, 'oncall.log');
      expect(oncall).toContain('alert firing D02');
      expect(oncall.indexOf('alert resolved D02')).toBeLessThan(oncall.indexOf('alert firing D02'));
      // Nothing after validation ran.
      expect(result.stdout).not.toContain('=== Deployment complete');
      // The rolled-back card goes out after the success card, so it is the one left standing.
      const discord = await settled(join(dir, 'discord.log'), (text) => /rolled back/i.test(text));
      expect(discord.trim().split('\n').at(-1)).toMatch(/rolled back/i);
    }, 25_000);

    it('reports a web rollback that ended during the health stage before validation, never as a success', () => {
      // The bake rolls back (and the hotswap ends) while deploy.sh is still joining its health checks, which pass.
      const { dir, result, stateDir } = fixture(
        { MOCK_GATE: '1', MOCK_BAKE_UNTIL_HEALTH: '1', MOCK_SWAP_EXIT: '3' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('The web bake ended before the release could be validated (exit 3).');
      expect(result.stdout).toContain('AUTO-ROLLED BACK to the previous container');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('rolledback');
      const phases: string[] = candidate?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases).not.toContain('validated');
      expect(phases).not.toContain('success');
      expect(readState(stateDir, 'last-successful')?.sha).toBe(shaA);
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
      // Paged as a rollback, with no success resolves before it.
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
      expect(existsSync(join(dir, '.deploy/notify.log')), 'no success card').toBe(false);
    }, 25_000);

    it('waits for a rollback under way before validating, and reports it as a rollback', () => {
      // rollback-started is in the spool; the rollback ends only once the health stage is over.
      const { dir, result, stateDir } = fixture(
        { MOCK_GATE: '1', MOCK_ROLLBACK_STARTED: '1', MOCK_BAKE_UNTIL_HEALTH: '1', MOCK_SWAP_EXIT: '3' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      const phases: string[] = readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases).not.toContain('success');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
    }, 25_000);

    it('never blocks the hotswap on its unread output while the health checks run', () => {
      // 110 KB, more than a pipe holds, written while deploy.sh reads nothing; the bake then rolls back after success.
      const { dir, result, stateDir } = fixture({ ...untilValidated, MOCK_BIG_LOG: '1', MOCK_SWAP_EXIT: '3' });
      expect(result.status, result.stderr).toBe(1);
      // The write finished before the release was validated: nothing waited for deploy.sh to read it.
      const atWrite = JSON.parse(readFileSync(join(dir, 'journal-at-big-log'), 'utf8'));
      expect(atWrite.phase).not.toBe('success');
      expect(atWrite.events.map((e: { phase: string }) => e.phase)).not.toContain('validated');
      // Every line still reaches the deploy log, and the late rollback is reported.
      expect(result.stdout.split('\n').filter((l) => l === `[hotswap]   new> ${'0'.repeat(1100)}`)).toHaveLength(100);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('bake-rolledback');
    }, 25_000);

    it('reports a bake that fails after the success even when deploy.sh is stopped during it', () => {
      // TERM once the success has gone out; the bake then ends with a failed rollback (exit 4), seen only by cleanup.
      const { dir, result, stateDir } = fixture(
        { ...untilValidated, MOCK_TERM_DEPLOY: '1', MOCK_SWAP_EXIT: '4' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).not.toBe(0);
      expect(result.stdout).toContain('Waiting for the web hotswap to end before exiting');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('bake-rollback-failed');
      expect(candidate?.bake).toBe('rollback-failed');
      const oncall = lines(dir, 'oncall.log');
      expect(oncall).toContain('alert firing D01');
      expect(oncall.lastIndexOf('alert resolved D01')).toBeLessThan(oncall.indexOf('alert firing D01'));
      expect(oncall).not.toContain('alert firing D04');
    }, 25_000);

    it('reports a failed rollback after validated as bake-rollback-failed and pages D01', () => {
      const { dir, result, stateDir } = fixture({ ...untilValidated, MOCK_SWAP_EXIT: '4' }, { beforeRun: oncallLog });
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('bake-rollback-failed');
      expect(lines(dir, 'oncall.log')).toContain('alert firing D01');
    }, 25_000);

    it('waits for the bake before deciding on a health failure, and reports its web rollback as before', () => {
      const { dir, result, stateDir } = fixture(
        {
          MOCK_GATE: '1',
          MOCK_SWAP_EXIT: '3',
          MOCK_LATE_FAILURE: '1',
          MOCK_LATE_RESTARTS: '2',
          MOCK_LATE_GROWS: '1',
          HEALTH_RECHECK_SECONDS: '0',
        },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('Waiting for the web bake to end before deciding');
      expect(result.stdout).toContain('AUTO-ROLLED BACK to the previous container');
      expect(result.stdout).not.toContain('Rolling back non-web services');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
    }, 25_000);
  });

  // bash leaves fd 200 open across exec, and the flock belongs to its open file description: what the self-restart
  // relies on to keep the lock.
  it.skipIf(process.platform !== 'linux' || spawnSync('flock', ['-V']).error !== undefined)(
    'keeps a flock on fd 200 across exec in bash',
    () => {
      const dir = mkdtempSync(join(tmpdir(), 'rmh-deploy-fd200-'));
      dirs.push(dir);
      const lock = join(dir, 'lock');
      const r = spawnSync(
        'bash',
        [
          '-c',
          `exec 200>>${quote(lock)}; flock -n 200 || exit 9
exec bash -c '[ /proc/$$/fd/200 -ef ${quote(lock)} ] || exit 3; flock -n 200 || exit 4; flock -n ${quote(lock)} true && exit 5; echo kept'`,
        ],
        { encoding: 'utf8', timeout: 10_000 },
      );
      expect(r.status, r.stderr).toBe(0);
      expect(r.stdout.trim()).toBe('kept');
    },
  );

  // Requests that find the lock held. Every one writes the queue file on arrival (the newest replaces the one before),
  // and once it holds the lock a request the queue file does not name exits superseded. Real flock(1) throughout.
  describe.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'requests that arrive while another deploy holds the lock',
    () => {
      // A deploy holding the lock while the request under test arrives: `body` runs under the lock (MOCK_ROOT set).
      const holdLock = (body: string) => {
        let holder: ReturnType<typeof spawn> | undefined;
        return {
          beforeRun: (fixtureDir: string) => {
            const script = join(fixtureDir, 'holder.sh');
            writeFileSync(script, `#!/bin/bash\n${body}\n`);
            const lock = join(fixtureDir, 'lock');
            holder = spawn('flock', [lock, 'bash', posix(script)], {
              stdio: 'ignore',
              detached: true,
              env: { ...process.env, MOCK_ROOT: posix(fixtureDir) },
            });
            for (let i = 0; i < 100 && spawnSync('flock', ['-n', lock, 'true']).status === 0; i++)
              spawnSync('sleep', ['0.02']);
          },
          release: () => {
            try {
              if (holder?.pid) process.kill(-holder.pid);
            } catch {
              /* already gone */
            }
          },
        };
      };
      const waitForQueue = 'for _ in $(seq 1 200); do [ -s "$MOCK_ROOT/queue" ] && break; sleep 0.05; done';
      const phasesOf = (stateDir: string, id: string) =>
        readState(stateDir, id)?.events.map((e: { phase: string }) => e.phase);
      const digests: Record<string, string> = {
        RELEASE_EXPECT_WEB_DIGEST: `sha256:${'1'.repeat(64)}`,
        RELEASE_EXPECT_FULL_DIGEST: `sha256:${'2'.repeat(64)}`,
      };

      it('pulls its images by digest while it waits for the lock, then deploys', () => {
        const lock = holdLock(`${waitForQueue}\ncp "$MOCK_ROOT/queue" "$MOCK_ROOT/saw-queue"\nsleep 1`);
        try {
          const { dir, result, stateDir } = fixture(
            { DEPLOY_RELEASE_ID: 'release-777-2', ...digests },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Queuing for redeploy');
          expect(result.stdout).toContain("Pulling this release's images by digest while it waits for the lock");
          expect(result.stdout).toContain('Queued deploy now executing');
          const [at, run, wait, refs] = readFileSync(join(dir, 'prefetch.log'), 'utf8').trim().split('|');
          expect(run).toBe('777');
          expect(wait).toBe('0');
          expect(refs).toBe(
            `ghcr.io/stickms/rmhstudios-app@sha256:${'1'.repeat(64)} ghcr.io/stickms/rmhstudios-app-full@sha256:${'2'.repeat(64)}`,
          );
          const lockAcquired = readState(stateDir, 'release-777-2')?.events.find(
            (e: { phase: string }) => e.phase === 'lock-acquired',
          )?.at;
          expect(Number(at)).toBeLessThan(lockAcquired);
          // The running deploy saw it waiting, and it left its entry in place once it ran.
          const saw = readFileSync(join(dir, 'saw-queue'), 'utf8');
          expect(saw.split('\n')[0]).toMatch(/^\d+$/);
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(saw);
        } finally {
          lock.release();
        }
      }, 25_000);

      // Line 1 the PID, line 2 the requested commit, line 3 the kind, line 4 the epoch second its lock wait runs out,
      // written to a temp file beside it and renamed.
      it('writes the queue file atomically: its PID, the commit it asks for, push or rollback, and its lock deadline', () => {
        const cases: Array<{ env: Record<string, string>; sha: string; kind: string }> = [
          { env: {}, sha: shaB, kind: 'push' },
          { env: { ALLOW_OLDER_DEPLOY: '1' }, sha: shaB, kind: 'rollback' },
          { env: { DEPLOY_EXPECT_LIVE_ID: 'release-previous' }, sha: shaB, kind: 'rollback' },
          { env: {}, sha: '', kind: 'push' },
        ];
        for (const c of cases) {
          const lock = holdLock(`${waitForQueue}\ncp "$MOCK_ROOT/queue" "$MOCK_ROOT/saw-queue"`);
          try {
            const t0 = Math.floor(Date.now() / 1000);
            const { dir, result } = fixture(
              { ...c.env, DEPLOY_LOCK_WAIT_SECONDS: '1234' },
              { realFlock: true, beforeRun: lock.beforeRun, sha: c.sha },
            );
            const t1 = Math.ceil(Date.now() / 1000);
            expect(result.status, result.stdout + result.stderr).toBe(0);
            const [pid, sha, kind, deadline, rest] = readFileSync(join(dir, 'saw-queue'), 'utf8').split('\n');
            expect(pid).toMatch(/^\d+$/);
            expect([sha, kind, rest]).toEqual([c.sha, c.kind, '']);
            expect(Number(deadline)).toBeGreaterThanOrEqual(t0 + 1234);
            expect(Number(deadline)).toBeLessThanOrEqual(t1 + 1234);
            const queue = posix(join(dir, 'queue'));
            expect(readFileSync(join(dir, 'mv.log'), 'utf8')).toBe(
              `-f ${queue}.${pid} ${queue}\n${pid}\n${c.sha}\n${c.kind}\n${deadline}\n`,
            );
          } finally {
            lock.release();
          }
        }
      }, 60_000);

      it('runs the newest waiter; an older one is superseded whichever of them takes the lock first', async () => {
        const lock = holdLock(`while [ ! -f "$MOCK_ROOT/go" ]; do sleep 0.05; done`);
        try {
          const { dir, env, stateDir, command } = prepare({}, { realFlock: true, beforeRun: lock.beforeRun });
          const queued = () =>
            existsSync(join(dir, 'queue')) ? readFileSync(join(dir, 'queue'), 'utf8').split('\n')[0] : '';
          const launch = (id: string, sha: string) => {
            const child = spawn(bash, ['--noprofile', '--norc', '-c', command(sha)], {
              env: { ...env, DEPLOY_RELEASE_ID: id },
              stdio: ['ignore', 'pipe', 'pipe'],
            });
            let out = '';
            child.stdout?.on('data', (d) => (out += d));
            child.stderr?.on('data', (d) => (out += d));
            const done = new Promise<{ status: number | null; out: string }>((ok) =>
              child.on('close', (status) => ok({ status, out })),
            );
            return { pid: String(child.pid), done };
          };
          const until = async (cond: () => boolean) => {
            for (let i = 0; i < 250 && !cond(); i++) await new Promise((ok) => setTimeout(ok, 20));
            expect(cond()).toBe(true);
          };
          const older = launch('release-older', shaB);
          await until(() => queued() === older.pid);
          const newer = launch('release-newer', shaC);
          await until(() => queued() === newer.pid);
          writeFileSync(join(dir, 'go'), '');
          const [o, n] = await Promise.all([older.done, newer.done]);
          expect(n.status, n.out).toBe(0);
          expect(o.status, o.out).toBe(0);
          expect(o.out).toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-older')).toEqual(['queued', 'superseded']);
          expect(phasesOf(stateDir, 'release-newer')).toContain('success');
          expect(readState(stateDir, 'live')?.sha).toBe(shaC);
          expect(readFileSync(join(dir, 'swaps'), 'utf8').trim().split('\n')).toHaveLength(1);
        } finally {
          lock.release();
        }
      }, 40_000);

      // The newer request has already deployed, and left its entry (PID 4194301 here, gone by now), when the older one
      // gets the lock.
      it('supersedes an older waiter after the newer one has run', () => {
        const lock = holdLock(`${waitForQueue}\nprintf '4194301\\n${shaC}\\npush\\n1\\n' > "$MOCK_ROOT/queue"`);
        try {
          const { result, stateDir, docker } = fixture({}, { realFlock: true, beforeRun: lock.beforeRun });
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-candidate')).toEqual(['queued', 'superseded']);
          expect(docker).toBe('');
        } finally {
          lock.release();
        }
      }, 25_000);

      // A newer request writes the queue file after the queued one has read it and while it deploys. Its entry must
      // survive, or it would exit as superseded once it got the lock, with nothing newer to run.
      it('leaves a newer request that queued while it deploys in the queue file', () => {
        const lock = holdLock(waitForQueue);
        const newer = `4194302\n${shaC}\npush\n9999999999\n`;
        try {
          const { dir, result, stateDir } = fixture(
            { MOCK_NEWER_QUEUED: newer },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Queued deploy now executing');
          expect(phasesOf(stateDir, 'release-candidate')).toContain('success');
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(newer);
        } finally {
          lock.release();
        }
      }, 25_000);

      // Nothing in deploy.sh removes the queue file, so one that is gone was removed by something else, and a newer
      // request it named may have been dropped. Refuse, loudly, rather than run what may be an older commit.
      it('refuses to deploy, as a failure, when the queue file vanished while it waited', () => {
        const lock = holdLock(`${waitForQueue}\nrm -f "$MOCK_ROOT/queue"`);
        try {
          const { result, stateDir, docker } = fixture(digests, { realFlock: true, beforeRun: lock.beforeRun });
          expect(result.status).toBe(1);
          expect(result.stdout).toContain('vanished while this request waited; not deploying');
          expect(result.stdout).not.toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-candidate')).toEqual(['queued', 'fail']);
          expect(docker).toBe('');
        } finally {
          lock.release();
        }
      }, 25_000);

      it('gives up on a wedged lock without removing a newer request from the queue file', () => {
        // A newer request (PID 4194300 here) replaces this one in the queue file while the lock stays held.
        const lock = holdLock(`${waitForQueue}\nprintf '4194300\\n${shaC}\\npush\\n' > "$MOCK_ROOT/queue"\nsleep 4`);
        try {
          const { dir, result } = fixture(
            { DEPLOY_LOCK_WAIT_SECONDS: '1', ...digests },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.stdout).toContain('Failed to acquire deploy lock within 1s');
          expect(result.status).toBe(1);
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(`4194300\n${shaC}\npush\n`);
          expect(readdirSync(dir).filter((f) => f.startsWith('queue.'))).toEqual([]);
        } finally {
          lock.release();
        }
      }, 25_000);

      // deploy.sh changes in the pull and re-execs itself. The lock must stay held through the exec: a request blocked
      // on it (started once this deploy held the lock) gets it only after this deploy has swapped and exited.
      it('keeps the lock through a self-restart', async () => {
        const { dir, result, stateDir } = fixture(
          { MOCK_SELF_UPDATE: '1', MOCK_LOCK_WAITER: '1' },
          { realFlock: true },
        );
        expect(result.status, result.stdout + result.stderr).toBe(0);
        expect(result.stdout).toContain('deploy.sh was updated during pull — restarting with the new version.');
        expect(result.stdout).toContain('keeping the deploy lock this process already holds');
        expect(result.stdout).not.toContain('Deploy already in progress');
        expect(existsSync(join(dir, 'queue'))).toBe(false);
        expect(readState(stateDir, 'live')?.sha).toBe(shaB);
        const waiter = join(dir, 'waiter');
        for (let i = 0; i < 150 && !existsSync(waiter); i++) await new Promise((ok) => setTimeout(ok, 20));
        expect(readFileSync(waiter, 'utf8').trim()).toBe('after');
      }, 25_000);
    },
  );

  it('fences a queued alarm rollback after a newer release takes over', () => {
    const { result, docker, stateDir } = fixture({
      DEPLOY_EXPECT_LIVE_ID: 'release-obsolete',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('pull ');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('superseded');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
});
