import { afterEach, describe, expect, it } from 'vitest';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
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
echo ::deploy-event::traffic-moved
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
  cat-file) [ "\${MOCK_UNREACHABLE:-0}" != 1 ] ;;
  merge-base) exit 1 ;;
  rev-parse)
    if [ "$2" = --verify ]; then printf '%s' "\${4%\\^*}";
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
  writeFileSync(join(dir, 'bin/curl'), '#!/bin/bash\nexit 0\n', {
    mode: 0o755,
  });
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
    ...extra,
  };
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
    const { result, docker } = fixture(
      { MOCK_NO_EXCHANGE_IMAGE: '1' },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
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
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:${shaB.slice(0, 7)}`);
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
