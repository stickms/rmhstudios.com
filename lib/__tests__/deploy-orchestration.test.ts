import { afterEach, describe, expect, it } from 'vitest';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { recordRelease, promoteRelease, readState } from '../../deploy/release-state.mjs';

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

function fixture(
  extra: Record<string, string> = {},
  options: {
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
  } = {},
) {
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
    'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\n' + (options.env ?? ''),
  );
  writeFileSync(join(dir, 'head'), shaA);
  writeFileSync(
    join(dir, 'deploy/hotswap-web.sh'),
    `#!/bin/bash
if [ "\${MOCK_LATE_FAILURE:-0}" = 1 ]; then
  while [ ! -s "$HEALTH_RESULT_FILE" ]; do sleep 0.02; done
  echo "\${MOCK_LATE_RESTARTS:-2}" > "$MOCK_ROOT/late-failure"
fi
echo swap >> "$MOCK_ROOT/swaps"
printf '%s|%s\\n' "\${DEPLOY_QUEUE_FILE:-}" "\${DEPLOY_PID:-}" > "$MOCK_ROOT/hotswap-env"
cp "$DEPLOY_HOLDER_FILE" "$MOCK_ROOT/holder-during-swap" 2>/dev/null || true
echo ::deploy-event::traffic-moved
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
    if [ "$3" = "${shaB}" ] && [ "\${MOCK_UNREACHABLE:-0}" = 1 ]; then exit 1; fi ;;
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
if [ "$1" = images ]; then
  f="$MOCK_ROOT/images-\${2##*/}"; [ ! -f "$f" ] || cat "$f"; exit 0
fi
case "$*" in
  # The pool-sizing step: MOCK_DB_BUDGET is what scripts/db-connection-budget.mjs printed (empty = nothing).
  *db-connection-budget*) [ -z "\${MOCK_DB_BUDGET:-}" ] || echo "$MOCK_DB_BUDGET"; exit 0 ;;
esac
if [ "$1" = pull ]; then
  # no-space: fails until the deploy has reclaimed (builder prune -af), or always
  if [ "\${MOCK_PULL_NOSPACE:-}" = always ] || { [ "\${MOCK_PULL_NOSPACE:-}" = 1 ] && [ ! -f "$MOCK_ROOT/reclaimed" ]; }; then
    echo 'write /var/lib/docker/tmp/layer: no space left on device' >&2; exit 1
  fi
  if [ "\${MOCK_PULL_FAIL:-0}" = 1 ]; then echo 'manifest unknown' >&2; exit 1; fi
  case "$2" in *rmhstudios-exchange*)
    if [ "\${MOCK_PULL_FAIL_EXCHANGE:-0}" = 1 ]; then echo 'manifest unknown' >&2; exit 1; fi ;;
  esac
fi
case "$*" in
  *'image inspect'*-exchange:latest*)
    [ "\${MOCK_NO_EXCHANGE_IMAGE:-0}" != 1 ] || exit 1 ;;
  *'builder prune -af'*) touch "$MOCK_ROOT/reclaimed" ;;
  *'migrate status'*)
    if [ "\${MOCK_MIGRATION_FAIL:-0}" = 1 ]; then echo 'Pending migration'; exit 1; fi ;;
  *'migrate deploy'*)
    if [ "\${MOCK_MIGRATION_FAIL:-0}" = 1 ]; then echo 'The \x60unsafe_migration\x60 migration started at 2026-10-23 failed'; echo P3009; exit 1; fi ;;
  *'{{.DockerRootDir}}'*) echo "$MOCK_ROOT" ;;
  *' ps -q exchange'*) echo fixture-exchange ;;
  *'{{.State.Health.Status}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_HEALTH:-healthy}" ;;
  *'{{.State.Status}} {{.RestartCount}} fixture-exchange'*) echo "\${MOCK_EXCHANGE_STATE:-running 0}" ;;
  *'--profile exchange up'*)
    if [ "\${MOCK_EXCHANGE_UP_FAIL:-0}" = 1 ]; then echo 'no such image: rmhstudios-prod-exchange:latest' >&2; exit 1; fi ;;
  *'{{.State.Running}} {{.RestartCount}}'*)
    if [ -f "$MOCK_ROOT/late-failure" ] && [ ! -f "$MOCK_ROOT/restored" ]; then
      n=$(cat "$MOCK_ROOT/late-failure"); echo "true $n"
      # A crash loop keeps restarting: every look at the container sees one more restart.
      [ "\${MOCK_LATE_GROWS:-0}" != 1 ] || echo $((n + 1)) > "$MOCK_ROOT/late-failure"
    else echo 'true 0'; fi ;;
  *' up -d '*) [ ! -f "$MOCK_ROOT/late-failure" ] || touch "$MOCK_ROOT/restored" ;;
  *' ps -q '*) echo fixture-worker ;;
  *'{{.State.Status}} {{.RestartCount}}'*) echo "\${MOCK_WIKI_STATE:-running 0}" ;;
  *'{{.RestartCount}}'*) echo 0 ;;
  *'{{.State.Health.Status}}'*) echo "\${MOCK_WIKI_HEALTH:-healthy}" ;;
  *'--profile wiki build'*)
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
exit 0
`,
    {
      mode: 0o755,
    },
  );
  // The prefetch the deploy starts while it waits for the lock: records what it was asked for, and when.
  writeFileSync(
    join(dir, 'deploy/prefetch-images.sh'),
    '#!/bin/bash\necho "$(date +%s%3N)|$PREFETCH_RUN_ID|$PREFETCH_LOCK_WAIT_SECONDS|$*" >> "$MOCK_ROOT/prefetch.log"\n',
  );
  copyFileSync(resolve('deploy/migrate-policy.sh'), join(dir, 'deploy/migrate-policy.sh'));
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
    DEPLOY_HOLDER_FILE: posix(join(dir, 'holder')),
    DEPLOY_QUEUE_POLL_SECONDS: '1',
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
    ...extra,
  };
  options.beforeRun?.(dir, stateDir);
  const command = `PATH=${quote(posix(join(dir, 'bin')))}:${quote(posix(dirname(process.execPath)))}:"$PATH"; export PATH; exec bash ${quote(posix(join(dir, 'deploy.sh')))} production ${shaB}`;
  const result = spawnSync(bash, ['--noprofile', '--norc', '-c', command], {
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
    const ran = (docker: string) => docker.includes('migrate status');

    it('skips migrate status and deploy when prisma/migrations is unchanged and the pool sizing reached the DB', () => {
      const { result, docker, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'Skipping prisma migrate status/deploy: nothing under prisma/migrations changed since the last successful release',
      );
      expect(ran(docker)).toBe(false);
      expect(docker).not.toContain('migrate deploy');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);

    it('runs the full check after all when the pool sizing could not reach the database, before any service starts', () => {
      const { result, docker } = fixture({ MOCK_MIGRATIONS_DIFF: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('did not reach the database; running the full migration check after all');
      expect(docker.indexOf('db-connection-budget')).toBeLessThan(docker.indexOf('migrate status'));
      expect(docker.indexOf('migrate status')).toBeLessThan(docker.indexOf(' up -d '));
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
        `prefetch-0-${now}-ffffffffffff sha256:fresh`,
      ].join('\n'),
      // A prefetch tag on a local repository is never a rollback image (prune_rollback_images).
      'rmhstudios-prod-app': [
        'latest 2026-12-08',
        'prefetch-1-2-aaaaaaaaaaaa 2026-12-08',
        'abc 2026-12-07',
        'def 2026-12-06',
      ].join('\n'),
    };
    const rmis = (docker: string) => docker.split('\n').filter((line) => line.startsWith('rmi '));

    it("drops consumed, superseded and expired prefetch tags, keeps a newer release's, and needs no pull reserve", () => {
      const { result, docker } = fixture({ ...env, DEPLOY_PULL_RESERVE_GB: '6' }, { images, fakeDisk: false });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain("This release's images are already on disk (prefetched by digest)");
      const removed = rmis(docker).join('\n');
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-${now}-${own}`);
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-400-${now}-cccccccccccc`);
      expect(removed).toContain('-eeeeeeeeeeee');
      expect(removed).not.toContain('-dddddddddddd');
      expect(removed).not.toContain('-ffffffffffff');
      // This release's own prefetch tag goes only after its :latest tag points at the image.
      expect(docker.indexOf(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-`)).toBeGreaterThan(
        docker.indexOf('rmhstudios-prod-app:latest'),
      );
      // The rollback trim counts SHA tags only: `def` is the one beyond the newest, the prefetch tag is not counted.
      expect(removed).toContain('rmi rmhstudios-prod-app:def');
      expect(removed).not.toContain('rmhstudios-prod-app:abc');
      expect(removed).not.toContain('rmhstudios-prod-app:prefetch');
    }, 25_000);
  });

  it('gives the hotswap the queue file and its PID, and records a bake cut short on the checklist and journal', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_BAKE_CUT: '1',
      DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
      DEPLOY_DISCORD_MSG_ID: '123456789',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const [queue, pid] = readFileSync(join(dir, 'hotswap-env'), 'utf8').trim().split('|');
    expect(queue).toBe(posix(join(dir, 'queue')));
    expect(pid).toMatch(/^\d+$/);
    expect(readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase)).toContain(
      'bake-cut-short',
    );
    const discord = readFileSync(join(dir, 'discord.log'), 'utf8').trim().split('\n');
    // The final card keeps the note on the bake line after the stage moved on.
    expect(discord.at(-1)).toContain(
      'Smoke test + bake (bake cut short at 2m 10s: a newer release is waiting (7/7 probes ok))',
    );
    expect(discord.at(-1)).toContain('deploy succeeded');
  }, 25_000);

  // A deploy.sh that holds the deploy lock (real flock(1)) while the deploy under test arrives. It writes the holder
  // file as the real one does after its fetch (`delay` seconds in, and not at all with `sha: null`), plays its journal
  // moves (`start` when it begins, `end` when its bake ends), and records what its bake would have seen in the queue
  // file: a live PID there is what cuts the bake short (bake_newer_release_waiting).
  const runningDeploy = (
    opts: {
      sha?: string | null;
      seconds?: number;
      delay?: number;
      start?: 'promote';
      end?: 'promote' | 'restore';
    } = {},
  ) => {
    let holder: ReturnType<typeof spawn> | undefined;
    return {
      beforeRun: (fixtureDir: string, stateDir: string) => {
        const sha = opts.sha === undefined ? shaC : opts.sha;
        recordRelease(stateDir, 'release-holder', shaC, 'queued');
        recordRelease(stateDir, 'release-holder', shaC, 'lock-acquired');
        mkdirSync(join(fixtureDir, 'running'));
        const script = join(fixtureDir, 'running/deploy.sh');
        writeFileSync(
          script,
          `#!/bin/bash
rs() { node "$MOCK_ROOT/deploy/release-state.mjs" "$@"; }
[ "$HOLDER_START" != promote ] || rs promote "$STATE" release-holder release-previous
sleep "$HOLDER_DELAY"
[ -z "$HOLDER_SHA" ] || printf '%s\\n%s\\n' $$ "$HOLDER_SHA" > "$MOCK_ROOT/holder"
sleep "$HOLDER_SECONDS"
[ ! -f "$MOCK_ROOT/queue" ] || cp "$MOCK_ROOT/queue" "$MOCK_ROOT/holder-saw-queue"
case "$HOLDER_END" in
  promote) rs promote "$STATE" release-holder release-previous ;;
  restore) rs restore "$STATE" release-holder ;;
esac
rm -f "$MOCK_ROOT/holder"
`,
        );
        const lock = join(fixtureDir, 'lock');
        holder = spawn('flock', [lock, 'bash', posix(script)], {
          stdio: 'ignore',
          detached: true,
          env: {
            ...process.env,
            PATH: `${dirname(process.execPath)}:${process.env.PATH ?? ''}`,
            MOCK_ROOT: posix(fixtureDir),
            STATE: posix(stateDir),
            HOLDER_SHA: sha ?? '',
            HOLDER_DELAY: String(opts.delay ?? 0),
            HOLDER_SECONDS: String(opts.seconds ?? 3),
            HOLDER_START: opts.start ?? '',
            HOLDER_END: opts.end ?? '',
          },
        });
        for (let i = 0; i < 100 && spawnSync('flock', ['-n', lock, 'true']).status === 0; i++)
          spawnSync('sleep', ['0.02']);
        // A journal move at the start lands before the deploy under test looks at `live`.
        for (let i = 0; i < 100 && opts.start && readState(stateDir, 'live')?.id !== 'release-holder'; i++)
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
  const phases = (stateDir: string) =>
    readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase);
  const digests = {
    RELEASE_EXPECT_WEB_DIGEST: `sha256:${'1'.repeat(64)}`,
    RELEASE_EXPECT_FULL_DIGEST: `sha256:${'2'.repeat(64)}`,
  };
  const saw = (dir: string) => {
    const file = join(dir, 'holder-saw-queue');
    return existsSync(file) ? readFileSync(file, 'utf8').split('\n')[0] : '';
  };
  const held = 'Waiting for the lock without queuing';

  it('tells the requests behind it which commit it ships, and clears that when it exits', () => {
    const { dir, result } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const [pid, sha] = readFileSync(join(dir, 'holder-during-swap'), 'utf8').trim().split('\n');
    expect(pid).toMatch(/^\d+$/);
    expect(sha).toBe(shaB);
    expect(existsSync(join(dir, 'holder')), 'removed at exit').toBe(false);
  }, 25_000);

  // A request in the queue file cuts the running release's bake short (bake_policy_preempt), so only one that is going
  // to ship whatever the running deploy does next may queue. The rest wait for the lock without queuing, and only the
  // checks after the lock end a request: the running deploy can still change `live` until it ends.
  describe.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'requests that arrive while another deploy holds the lock',
    () => {
      it('pulls its images by digest while it waits for the lock, then deploys', () => {
        const running = runningDeploy({ seconds: 2 });
        try {
          const { dir, result, stateDir } = fixture(
            { DEPLOY_RELEASE_ID: 'release-777-2', ...digests },
            { realFlock: true, beforeRun: running.beforeRun },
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
          // The running deploy's bake saw it waiting, and it cleared its entry once it ran.
          expect(saw(dir)).toMatch(/^\d+$/);
          expect(existsSync(join(dir, 'queue'))).toBe(false);
        } finally {
          running.release();
        }
      }, 25_000);

      // Review finding: a late webhook for a commit between live (A) and the deploy in flight (C), which has not
      // promoted yet, used to pass a check against live alone, queue, cut C's bake and then be skipped.
      it('does not queue a late push the running deploy already contains, though it has not promoted yet', () => {
        const running = runningDeploy({ seconds: 3, end: 'promote' });
        try {
          const { dir, result, stateDir, docker } = fixture(
            { MOCK_ANCESTOR_PAIRS: `${shaB}:${shaC}`, ...digests },
            { realFlock: true, beforeRun: running.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain(held);
          expect(result.stdout).toContain(`${shaB.slice(0, 12)} is already contained in ${shaC.slice(0, 12)}`);
          expect(result.stdout).not.toContain('Queuing for redeploy');
          expect(saw(dir), 'the running bake never saw it waiting').toBe('');
          expect(existsSync(join(dir, 'prefetch.log')), 'no prefetch').toBe(false);
          // Once it holds the lock, C is live and the check after the fetch skips it.
          expect(result.stdout).toContain(`is OLDER than the live ${shaC.slice(0, 12)}`);
          expect(docker).toBe('');
          expect(phases(stateDir)).toEqual(['queued', 'lock-acquired', 'fetch']);
        } finally {
          running.release();
        }
      }, 25_000);

      // Review finding: the guard for A rolls A back while C is still before traffic. It must not cut C's bake.
      it('does not queue a rollback while another deploy is in flight, and refuses it once that deploy is live', () => {
        const running = runningDeploy({ seconds: 3, end: 'promote' });
        try {
          const { dir, result, stateDir, docker } = fixture(
            { DEPLOY_EXPECT_LIVE_ID: 'release-previous', ...digests },
            { realFlock: true, beforeRun: running.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain(held);
          expect(result.stdout).not.toContain('Queuing for redeploy');
          expect(saw(dir)).toBe('');
          expect(result.stdout).toContain('A newer release is serving; refusing stale rollback.');
          expect(docker).not.toContain('pull ');
          expect(phases(stateDir)).toEqual(['queued', 'lock-acquired', 'superseded']);
          expect(readState(stateDir, 'live')?.id).toBe('release-holder');
        } finally {
          running.release();
        }
      }, 25_000);

      // Review finding: `live` moves back when the running deploy's bake fails. A rollback of the release that is
      // live again, or a late push the restored release does not contain, must not have been ended before the lock.
      it('deploys a waiting rollback when the running deploy rolls itself back after the request arrived', () => {
        const running = runningDeploy({ seconds: 3, start: 'promote', end: 'restore' });
        try {
          const { dir, result, stateDir } = fixture(
            { DEPLOY_EXPECT_LIVE_ID: 'release-previous' },
            { realFlock: true, beforeRun: running.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain(held);
          expect(saw(dir)).toBe('');
          expect(result.stdout).not.toContain('refusing stale rollback');
          expect(phases(stateDir)).toContain('success');
          expect(readState(stateDir, 'live')?.sha).toBe(shaB);
        } finally {
          running.release();
        }
      }, 25_000);
      it('deploys a waiting late push when the running deploy that contains it rolls itself back', () => {
        const running = runningDeploy({ seconds: 3, start: 'promote', end: 'restore' });
        try {
          const { dir, result, stateDir } = fixture(
            { MOCK_ANCESTOR_PAIRS: `${shaB}:${shaC}` },
            { realFlock: true, beforeRun: running.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain(held);
          expect(saw(dir)).toBe('');
          expect(result.stdout).not.toContain('is OLDER than the live');
          expect(phases(stateDir)).toContain('success');
          expect(readState(stateDir, 'live')?.sha).toBe(shaB);
        } finally {
          running.release();
        }
      }, 25_000);

      it('does not queue a push the live release already contains', () => {
        const running = runningDeploy({ seconds: 4 });
        try {
          const { dir, result } = fixture(
            { MOCK_ANCESTOR_PAIRS: `${shaB}:${shaA}`, DEPLOY_LOCK_WAIT_SECONDS: '2' },
            { realFlock: true, beforeRun: running.beforeRun },
          );
          expect(result.stdout).toContain(`${shaB.slice(0, 12)} is already contained in the live ${shaA.slice(0, 12)}`);
          expect(result.stdout).toContain('Failed to acquire deploy lock within 2s');
          expect(result.status).toBe(1);
          expect(existsSync(join(dir, 'queue'))).toBe(false);
        } finally {
          running.release();
        }
      }, 25_000);

      it('queues a push the clone does not have yet, or one with ALLOW_OLDER_DEPLOY=1', () => {
        for (const extra of [{ MOCK_MISSING: shaB }, { MOCK_ANCESTOR: '1', ALLOW_OLDER_DEPLOY: '1' }] as Record<string, string>[]) {
          const running = runningDeploy({ seconds: 4 });
          try {
            const { dir, result } = fixture(
              { DEPLOY_LOCK_WAIT_SECONDS: '2', ...extra },
              { realFlock: true, beforeRun: running.beforeRun },
            );
            // It queued, then gave up on the lock the running release still holds.
            expect(result.stdout).toContain('Queuing for redeploy');
            expect(result.stdout).toContain('Failed to acquire deploy lock within 2s');
            expect(result.status).toBe(1);
            // A request that gave up takes itself out of the queue file.
            expect(existsSync(join(dir, 'queue'))).toBe(false);
          } finally {
            running.release();
          }
        }
      }, 25_000);

      it('looks again until the running deploy names its commit, and never queues while it has not', () => {
        const late = runningDeploy({ seconds: 3, delay: 1 });
        try {
          const { dir, result } = fixture({}, { realFlock: true, beforeRun: late.beforeRun });
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Queuing for redeploy');
          expect(saw(dir)).toMatch(/^\d+$/);
        } finally {
          late.release();
        }
        // A holder that never writes the holder file (an older deploy.sh): the request waits without queuing.
        const silent = runningDeploy({ seconds: 4, sha: null });
        try {
          const { dir, result } = fixture(
            { DEPLOY_LOCK_WAIT_SECONDS: '2' },
            { realFlock: true, beforeRun: silent.beforeRun },
          );
          expect(result.stdout).not.toContain('Queuing for redeploy');
          expect(result.stdout).toContain('Failed to acquire deploy lock within 2s');
          expect(existsSync(join(dir, 'queue'))).toBe(false);
        } finally {
          silent.release();
        }
      }, 25_000);

      // Another request already in the queue file, played by a live deploy.sh process: `arrived` is its second line.
      const queued = (arrived: string) => {
        let other: ReturnType<typeof spawn> | undefined;
        return {
          beforeRun: (fixtureDir: string) => {
            mkdirSync(join(fixtureDir, 'queued'));
            writeFileSync(join(fixtureDir, 'queued/deploy.sh'), 'sleep 20\n');
            other = spawn('bash', [posix(join(fixtureDir, 'queued/deploy.sh'))], { stdio: 'ignore' });
            writeFileSync(join(fixtureDir, 'queue'), `${other.pid}\n${arrived}\n`);
            return String(other.pid);
          },
          release: () => other?.kill(),
        };
      };
      it('a request that is not queued yields, once it holds the lock, to one that is', () => {
        const running = runningDeploy({ seconds: 2 });
        const other = queued('1');
        let otherPid = '';
        try {
          const { dir, result, stateDir, docker } = fixture(
            { MOCK_ANCESTOR_PAIRS: `${shaB}:${shaC}` },
            {
              realFlock: true,
              beforeRun: (d, s) => {
                otherPid = other.beforeRun(d);
                running.beforeRun(d, s);
              },
            },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain(held);
          expect(result.stdout).toContain('Superseded by a newer deploy request');
          expect(docker).toBe('');
          expect(phases(stateDir)).toEqual(['queued', 'superseded']);
          expect(readFileSync(join(dir, 'queue'), 'utf8').split('\n')[0]).toBe(otherPid);
        } finally {
          running.release();
          other.release();
        }
      }, 25_000);
      it('replaces an older queued request, but not one that arrived after it', () => {
        for (const [arrived, replaces] of [
          ['1', true],
          ['9000000000000000000', false],
        ] as const) {
          const running = runningDeploy({ seconds: 2 });
          const other = queued(arrived);
          let otherPid = '';
          try {
            const { dir, result, stateDir } = fixture(
              {},
              {
                realFlock: true,
                beforeRun: (d, s) => {
                  otherPid = other.beforeRun(d);
                  running.beforeRun(d, s);
                },
              },
            );
            expect(result.status, result.stdout + result.stderr).toBe(0);
            if (replaces) {
              // It arrived after the queued one, so it runs next (the older one is superseded at its own turn).
              expect(result.stdout).toContain('Queuing for redeploy');
              expect(saw(dir)).toMatch(/^\d+$/);
              expect(saw(dir)).not.toBe(otherPid);
              expect(phases(stateDir)).toContain('success');
            } else {
              expect(result.stdout).toContain('A request that arrived later is already queued');
              expect(saw(dir)).toBe(otherPid);
              expect(result.stdout).toContain('Superseded by a newer deploy request');
              expect(phases(stateDir)).toEqual(['queued', 'superseded']);
            }
          } finally {
            running.release();
            other.release();
          }
        }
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
