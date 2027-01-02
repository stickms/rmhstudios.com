/**
 * The hermetic host the deploy orchestration tests run the real deploy.sh on (./*.test.ts). It was one 2,000-line test
 * file, which alone set the end of its test shard; as several files the shards run its parts side by side. Every
 * fixture is a private directory with its own lock and queue files, so the parts share no state.
 */
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { recordRelease, promoteRelease } from '../../../deploy/release-state.mjs';

// Execute the real orchestrator. Its Git, Docker, HTTP and hotswap boundaries
// are hermetic executables; no database, daemon or production service is touched.
/** Every fixture directory a test made, for `cleanup`. A test that makes a directory of its own pushes it here. */
export const dirs: string[] = [];
/** Each test file runs it after every test (`afterEach(cleanup)`): a module its files share cannot hold the hook. */
export function cleanup() {
  for (const dir of dirs.splice(0))
    rmSync(dir, {
      recursive: true,
      force: true,
    });
}
export const shaA = 'a'.repeat(40),
  shaB = 'b'.repeat(40),
  shaC = 'c'.repeat(40);
export const posix = (value: string) =>
  value.replaceAll('\\', '/').replace(/^([A-Za-z]):/, (_, drive: string) => `/${drive.toLowerCase()}`);
export const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
export const bash = process.platform === 'win32' ? 'C:/Program Files/Git/bin/bash.exe' : 'bash';

export type FixtureOptions = {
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
export function prepare(extra: Record<string, string> = {}, options: FixtureOptions = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-deploy-orchestration-'));
  dirs.push(dir);
  mkdirSync(join(dir, 'deploy'));
  mkdirSync(join(dir, 'bin'));
  copyFileSync(resolve('deploy.sh'), join(dir, 'deploy.sh'));
  cpSync(resolve('deploy/stages'), join(dir, 'deploy/stages'), { recursive: true });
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
# only once that has returned, recording that it did (prepare-stopped). Its PID is in prepare.pid, and \`discard\`
# records whether that prepare was still running when the discard began (discard-saw: running or ended).
case "\${1:-}" in
  prepare)
    echo "$$" > "$MOCK_ROOT/prepare.pid"
    echo "prepare $(date +%s%3N) \${DATABASE_POOL_SIZE:-unset}" >> "$MOCK_ROOT/prepares"
    echo '[hotswap] Prepared rmhstudios-prod-web-green on 7015 (mock).'
    if [ "\${MOCK_PREPARE_INFLIGHT:-0}" = 1 ]; then
      trap 'date +%s%3N > "$MOCK_ROOT/prepare-stopped"; exit 143' TERM
      sleep 3
      sleep 30 & wait
    fi
    if [ "\${MOCK_PREPARE_HOLD:-0}" = 1 ]; then exec sleep 30; fi
    exit "\${MOCK_PREPARE_EXIT:-0}" ;;
  discard)
    echo discard >> "$MOCK_ROOT/discards"
    pid=$(cat "$MOCK_ROOT/prepare.pid" 2>/dev/null)
    if [ -n "$pid" ] && grep -qs hotswap-web "/proc/$pid/cmdline"; then echo running; else echo ended; fi > "$MOCK_ROOT/discard-saw"
    exit 0 ;;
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
  # deploy/migrate-policy.sh: 1 = drizzle/ changed (the check runs), 0 = unchanged.
  diff) exit "\${MOCK_MIGRATIONS_DIFF:-1}" ;;
  rev-parse)
    if [ "$2" = --verify ]; then [[ " \${MOCK_MISSING:-} " != *" \${4%\\^*} "* ]] || exit 1; printf '%s' "\${4%\\^*}";
    elif [ "$2" = --is-shallow-repository ]; then echo false;
    elif [ "$2" = --short ]; then cut -c1-12 "$MOCK_ROOT/head";
    else cat "$MOCK_ROOT/head"; fi ;;
  reset)
    target="$3"; [ "$target" != origin/main ] || target="${shaC}"
    printf '%s' "$target" > "$MOCK_ROOT/head"
    # MOCK_RESET_RUN: what else the checkout changes, once (a shell command run in the repository).
    if [ -n "\${MOCK_RESET_RUN:-}" ] && [ ! -f "$MOCK_ROOT/reset-ran" ]; then
      touch "$MOCK_ROOT/reset-ran"; ( cd "$MOCK_ROOT" && eval "$MOCK_RESET_RUN" )
    fi
    if [ "\${MOCK_SELF_UPDATE:-0}" = 1 ] && [ ! -f "$MOCK_ROOT/updated" ]; then
      touch "$MOCK_ROOT/updated"; printf '\\n# script update\\n' >> "$MOCK_ROOT/\${MOCK_SELF_UPDATE_FILE:-deploy.sh}"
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
  # The containers' memory limits: one container, with its cgroup files in $MOCK_ROOT/cgroup.
  'ps -q --filter label=com.docker.compose.project='*) echo fixture-web; exit 0 ;;
  *'{{.HostConfig.Memory}}'*) echo '/rmhstudios-prod-web-blue fixture-web 2415919104'; exit 0 ;;
  *'{{.State.Running}} {{.Created}}'*) [ -z "\${MOCK_LIVE_WEB:-}" ] || echo "$MOCK_LIVE_WEB"; exit 0 ;;
  # Its environment: MOCK_LIVE_ENV, by default the fixture's DATABASE_URL.
  *'{{range .Config.Env}}'*) printf '%s\\n' "\${MOCK_LIVE_ENV-DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh}"; exit 0 ;;
  # The same script piped into it: MOCK_LIVE_BUDGET is its answer, MOCK_LIVE_EXIT its exit code.
  'exec -i '*'--input-type=module -')
    cat > "$MOCK_ROOT/live-budget-script"
    [ -z "\${MOCK_LIVE_BUDGET:-}" ] || echo "$MOCK_LIVE_BUDGET"; exit "\${MOCK_LIVE_EXIT:-0}" ;;
esac
# The crossing: MOCK_CROSSING is "<settings> <binary>" of the one that runs (empty = none does); the release's is "new new".
case "$*" in
  *'{{.State.Running}} rmhstudios-prod-crossing'*) [ -z "\${MOCK_CROSSING:-}" ] || echo true; exit 0 ;;
  *'config-hash"}} rmhstudios-prod-crossing'*) echo "\${MOCK_CROSSING%% *}"; exit 0 ;;
  *'exec rmhstudios-prod-crossing sha256sum '*) echo "\${MOCK_CROSSING##* }  /app/web-rs/rmh-crossing"; exit 0 ;;
  *'config --hash crossing'*) echo 'crossing new'; exit 0 ;;
  *'ps -aq --filter name=^/rmhstudios-prod-crossing$'*) [ -z "\${MOCK_CROSSING:-}" ] || echo fixture-crossing; exit 0 ;;
  *'--entrypoint sha256sum '*rmh-crossing*) echo 'new  /app/web-rs/rmh-crossing'; exit 0 ;;
  *'rmh-crossing health'*) exit "\${MOCK_CROSSING_HEALTH:-0}" ;;
  *'--profile crossing up'*)
    echo "\${CROSSING_SECRET:-}" > "$MOCK_ROOT/crossing-key"
    if [ "\${MOCK_CROSSING_UP_FAIL:-0}" = 1 ]; then echo 'port is already allocated' >&2; exit 1; fi; exit 0 ;;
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
  *'scripts/db/migrate.mjs'*)
    # MOCK_MIGRATE_NOSTART=n: the first n containers never start (a daemon error, nothing from the script; n = always).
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
        echo "Database not reachable: connect ECONNREFUSED db:5432"; exit 3
      fi
    fi
    if [ "\${MOCK_MIGRATION_FAIL:-0}" = 1 ]; then echo 'Applying migration unsafe_migration'; echo 'Migration error: Migration unsafe_migration failed: syntax error'; exit 1; fi
    echo 'Nothing to apply.' ;;
  *'{{.DockerRootDir}}'*) echo "$MOCK_ROOT" ;;
  *' ps -q exchange'*) echo fixture-exchange ;;
  *'{{.State.Health.Status}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_HEALTH:-healthy}" ;;
  *'{{.State.Status}} {{.RestartCount}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_STATE:-running 0}" ;;
  *'--profile exchange up'*)
    if [ "\${MOCK_EXCHANGE_UP_FAIL:-0}" = 1 ]; then echo 'no such image: rmhstudios-prod-exchange:latest' >&2; exit 1; fi ;;
  *'{{.State.Running}} {{.RestartCount}}'*)
    # MOCK_FLAP_FIRST_WAVE=1: every look sees one more restart until the first wave has reported, then none: the
    # first wave never sees a worker steady and fails it, the second look finds it settled.
    if [ "\${MOCK_FLAP_FIRST_WAVE:-0}" = 1 ] && [ ! -s "$HEALTH_RESULT_FILE" ]; then
      n=$(( $(cat "$MOCK_ROOT/flaps" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$MOCK_ROOT/flaps"; echo "true $n"
    elif [ "\${MOCK_FLAP_FIRST_WAVE:-0}" = 1 ]; then echo "true $(cat "$MOCK_ROOT/flaps" 2>/dev/null || echo 0)"
    # MOCK_FLAP_UNTIL=k: the workers restart from the first look on, one restart per look, until k restarts (then
    # they are stable).
    elif [ -n "\${MOCK_FLAP_UNTIL:-}" ] && [ ! -f "$MOCK_ROOT/restored" ]; then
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
    '#!/bin/bash\necho "$(( ${EPOCHREALTIME/[.,]/} / 1000 ))|$PREFETCH_RUN_ID|$PREFETCH_LOCK_WAIT_SECONDS|$*" >> "$MOCK_ROOT/prefetch.log"\n',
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
  const cgroup = join(dir, 'cgroup/system.slice/docker-fixture-web.scope');
  mkdirSync(cgroup, { recursive: true });
  writeFileSync(join(cgroup, 'memory.current'), '1048576000\n');
  writeFileSync(join(cgroup, 'memory.peak'), '2097152000\n');
  writeFileSync(join(cgroup, 'memory.stat'), 'anon 943718400\nfile 104857600\n');
  writeFileSync(
    join(dir, 'meminfo'),
    'MemTotal: 8192000 kB\nMemAvailable: 2048000 kB\nSwapTotal: 4096000 kB\nSwapFree: 3072000 kB\n',
  );
  const env = {
    ...process.env,
    DEPLOY_CGROUP_ROOT: posix(join(dir, 'cgroup')),
    DEPLOY_MEMINFO: posix(join(dir, 'meminfo')),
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
    WORKER_POLL_SECONDS: '0.1',
    WORKER_HEALTH_DEADLINE_SECONDS: '2',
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

export function fixture(extra: Record<string, string> = {}, options: FixtureOptions & { sha?: string } = {}) {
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

export const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));
// Polls (up to 8 s) until the file exists and passes the check: for what a background job writes after deploy.sh exits.
export async function settled(path: string, ready: (text: string) => boolean = () => true) {
  for (let i = 0; i < 400; i++) {
    if (existsSync(path) && ready(readFileSync(path, 'utf8'))) break;
    await pause(20);
  }
  return existsSync(path) ? readFileSync(path, 'utf8') : '';
}

/** The `docker pull` lines of the fake docker's log. */
export const pulls = (docker: string) => docker.split('\n').filter((line) => line.startsWith('pull '));
/** The compose calls that name the exchange's profile. */
export const exchangeLines = (docker: string) =>
  docker.split('\n').filter((line) => line.includes('--profile exchange'));
/** Fixture options with the exchange on: its secret in the env file. */
export const ON = { env: 'RMX_INTERNAL_SECRET=s3cret\n' };
/** The compose calls that name the wiki's profile. */
export const wikiLines = (docker: string) => docker.split('\n').filter((line) => line.includes('--profile wiki'));
