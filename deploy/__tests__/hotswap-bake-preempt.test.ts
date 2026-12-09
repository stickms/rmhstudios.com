import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

/**
 * The real deploy/hotswap-web.sh, with docker, curl and the smoke test stubbed, run through a flip and a bake with
 * one-second probe intervals. It checks the wiring around bake_policy_preempt: the bake ends early as a PASS only while
 * a push of a commit that descends from the one this deploy shipped (DEPLOY_HOLDER_SHA) waits in deploy.sh's queue
 * file, says so on the checklist note and in the journal event, and runs in full otherwise. The repository is real:
 * two empty commits with fixed dates, so every harness has the same SHAs, PARENT and CHILD.
 */
const dirs: string[] = [];
const children: ChildProcess[] = [];
afterEach(() => {
  for (const c of children.splice(0)) c.kill();
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

// Two empty commits with fixed identities and dates in `dir`: the same SHAs in every repository made this way.
function commits(dir: string) {
  const git = (...args: string[]) => {
    const r = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], {
      cwd: dir,
      encoding: 'utf8',
      env: {
        PATH: '/usr/bin:/bin',
        GIT_AUTHOR_DATE: '2026-01-01T00:00:00Z',
        GIT_COMMITTER_DATE: '2026-01-01T00:00:00Z',
      },
    });
    if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
    return r.stdout.trim();
  };
  git('init', '-q', '-b', 'main');
  git('commit', '-q', '--allow-empty', '-m', 'parent');
  const parent = git('rev-parse', 'HEAD');
  git('commit', '-q', '--allow-empty', '-m', 'child');
  return { parent, child: git('rev-parse', 'HEAD') };
}
const { parent: PARENT, child: CHILD } = (() => {
  const d = mkdtempSync(join(tmpdir(), 'rmh-hotswap-shas-'));
  try {
    return commits(d);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
})();

const DOCKER_STUB = `#!/bin/bash
case "$*" in
  *'{{.State.Running}} {{.RestartCount}}'*) echo 'true 0' ;;
  *'{{.RestartCount}}'*) echo 0 ;;
  *'{{.State.Running}}'*) echo true ;;
  *'{{.Image}}'*) echo sha256:old ;;
  *'{{.Id}}'*) echo sha256:new ;;
esac
exit 0
`;

type Stubs = { curl?: string; docker?: string; ss?: string };

function harness(
  env: Record<string, string>,
  smoke = '#!/bin/bash\nexit "${MOCK_SMOKE_RC:-0}"\n',
  stubs: Stubs = {},
  args: string[] = [],
) {
  const { dir, command, options } = harnessCommand(env, smoke, stubs, args);
  const result = spawnSync(command[0]!, command.slice(1), { ...options, encoding: 'utf8', timeout: 40_000 });
  return { dir, result, out: result.stdout + result.stderr };
}

// The host harness() runs the script on, and how to start it there.
function harnessCommand(env: Record<string, string>, smoke: string, stubs: Stubs, args: string[]) {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-hotswap-bake-'));
  dirs.push(dir);
  commits(dir);
  mkdirSync(join(dir, 'deploy'));
  mkdirSync(join(dir, 'bin'));
  copyFileSync(resolve('deploy/hotswap-web.sh'), join(dir, 'deploy/hotswap-web.sh'));
  copyFileSync(resolve('deploy/bake-policy.sh'), join(dir, 'deploy/bake-policy.sh'));
  writeFileSync(join(dir, 'deploy/smoke-test.sh'), smoke, { mode: 0o755 });
  writeFileSync(join(dir, 'bin/curl'), stubs.curl ?? '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  // Reload mode `root` runs apachectl itself, so the flip costs no wait for the reload unit.
  writeFileSync(join(dir, 'bin/apachectl'), '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  writeFileSync(join(dir, 'bin/docker'), stubs.docker ?? DOCKER_STUB, { mode: 0o755 });
  // No connections to drain unless a test says otherwise (the host's own ss would count real sockets).
  writeFileSync(join(dir, 'bin/ss'), stubs.ss ?? '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  const command = ['/bin/bash', join(dir, 'deploy/hotswap-web.sh'), ...args];
  const options = {
    env: {
      PATH: `${join(dir, 'bin')}:/usr/bin:/bin`,
      REPO_DIR: dir,
      ACTIVE_CONF: join(dir, 'active.conf'),
      HOTSWAP_RELOADER: 'root',
      DRAIN_SECONDS: '0',
      BAKE_GRACE_SECONDS: '0',
      BAKE_INTERVAL: '1',
      DOCKER_BIN: join(dir, 'bin/docker'),
      ...env,
    },
  };
  return { dir, command, options };
}

// A stand-in for the deploy waiting on the lock: deploy.sh writes its PID, target commit, kind and lock deadline (epoch
// seconds; a full 2700 s wait from now by default) to the queue file.
function queuedDeploy(sha = CHILD, kind = 'push', lockLeft = 2700) {
  const d = mkdtempSync(join(tmpdir(), 'rmh-hotswap-queue-'));
  dirs.push(d);
  const waiting = spawn('/bin/bash', ['-c', 'exec -a deploy.sh sleep 60'], { stdio: 'ignore' });
  children.push(waiting);
  const queue = join(d, 'queue');
  writeFileSync(queue, `${waiting.pid}\n${sha}\n${kind}\n${Math.floor(Date.now() / 1000) + lockLeft}\n`);
  return { queue, pid: String(waiting.pid) };
}
// This deploy shipped PARENT.
const shipped: Record<string, string> = { DEPLOY_PID: '1', DEPLOY_HOLDER_SHA: PARENT };

describe.skipIf(process.platform !== 'linux')('hotswap bake: a newer release cuts it short', () => {
  it('ends a clean bake early, as a pass, once the minimum has passed and a descendant push waits', () => {
    const { queue } = queuedDeploy();
    const t0 = Date.now();
    const { result, out } = harness({ BAKE_SECONDS: '60', DEPLOY_QUEUE_FILE: queue, ...shipped });
    expect(result.status, out).toBe(0);
    expect(out).toContain('a waiting newer release may end it after 2s if no round has failed past the startup grace');
    expect(out).toMatch(/Bake passed early — bake cut short at \d+s: a newer release is waiting/);
    expect(out).toMatch(/^::deploy-note::bake cut short at \d+s: a newer release is waiting \(\d+\/\d+ probes ok\)$/m);
    expect(out).toMatch(/^::deploy-event::bake-cut-short$/m);
    expect(out).toContain('Hotswap complete');
    expect(Date.now() - t0).toBeLessThan(30_000); // not the 60 s bake
  }, 45_000);

  it('runs the full bake when nothing waits, or the waiting PID is this deploy', () => {
    const { queue, pid } = queuedDeploy();
    const own = harness({ BAKE_SECONDS: '3', DEPLOY_QUEUE_FILE: queue, DEPLOY_PID: pid, DEPLOY_HOLDER_SHA: PARENT });
    expect(own.result.status, own.out).toBe(0);
    expect(own.out).toContain('Bake passed.');
    expect(own.out).not.toContain('bake-cut-short');
    const none = harness({ BAKE_SECONDS: '3' });
    expect(none.result.status, none.out).toBe(0);
    expect(none.out).toContain('Bake passed.');
    expect(none.out).not.toContain('bake-cut-short');
  }, 45_000);

  it('runs the full bake when a round past the grace failed, even though later rounds passed', () => {
    const { queue } = queuedDeploy();
    // Call 1 is the smoke gate right after the flip; call 2, the first bake round, is slow; every later round is OK.
    const smoke =
      '#!/bin/bash\nn=$(( $(cat "$REPO_DIR/smoke-calls" 2>/dev/null || echo 0) + 1 ))\necho "$n" > "$REPO_DIR/smoke-calls"\n[ "$n" != 2 ] || exit 2\nexit 0\n';
    const r = harness({ BAKE_SECONDS: '5', DEPLOY_QUEUE_FILE: queue, ...shipped }, smoke);
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('bake probe failed (slow or unreachable)');
    expect(r.out).toContain('Bake passed.');
    expect(r.out).not.toContain('bake-cut-short');
  }, 45_000);

  it('runs the full bake, and says why, when the waiting request will not replace this release', () => {
    const cases: Array<{ sha: string; kind: string; why: string; holder?: string; lockLeft?: number }> = [
      // A late push for an older commit: this deploy shipped CHILD, the waiter asks for its parent.
      { sha: PARENT, kind: 'push', why: 'does not descend from' },
      { sha: CHILD, kind: 'push', why: 'is for this same commit' },
      { sha: PARENT, kind: 'rollback', why: 'is a rollback, not a push' },
      { sha: '', kind: 'push', why: 'names no commit: a branch-tip run' },
      // A descendant push that would give up on the lock before this deploy finishes its health checks.
      { sha: CHILD, kind: 'push', why: 'gives up on the lock in less than', holder: PARENT, lockLeft: 300 },
    ];
    for (const c of cases) {
      const { queue } = queuedDeploy(c.sha, c.kind, c.lockLeft);
      const r = harness({
        BAKE_SECONDS: '3',
        DEPLOY_QUEUE_FILE: queue,
        DEPLOY_PID: '1',
        DEPLOY_HOLDER_SHA: c.holder ?? CHILD,
      });
      expect(r.result.status, r.out).toBe(0);
      expect(r.out).toContain('a request waits for the deploy lock, but the bake runs in full');
      expect(r.out).toContain(c.why);
      // Said once, not every round.
      expect(r.out.split('a request waits for the deploy lock').length - 1).toBe(1);
      expect(r.out).toContain('Bake passed.');
      expect(r.out).not.toContain('bake-cut-short');
    }
  }, 60_000);

  it('runs the full bake with BAKE_PREEMPT=0', () => {
    const { queue } = queuedDeploy();
    const off = harness({ BAKE_SECONDS: '3', DEPLOY_QUEUE_FILE: queue, ...shipped, BAKE_PREEMPT: '0' });
    expect(off.result.status, off.out).toBe(0);
    expect(off.out).toContain('Bake passed.');
    expect(off.out).not.toContain('bake-cut-short');
  }, 45_000);
});

/**
 * What the rollback does with the KIND of evidence (BAKE_REASON_KIND). The old release is blue on 7005, the new one green
 * on 7015. A rollback called only by slow or unreachable answers flips back only to an old container whose own
 * /api/ready answers; one called by broken answers needs only the old container's `/`, as before.
 */
describe.skipIf(process.platform !== 'linux')('hotswap rollback: slow answers and a dependency both releases share', () => {
  // The old container renders `/` but its /api/ready fails, as both releases' would in a Redis outage.
  const oldNotReady = '#!/bin/bash\ncase "$*" in *:7005/api/ready*) exit 22 ;; esac\nexit 0\n';
  const quick = { GATE_BUDGET_SECONDS: '0', ROLLBACK_READY_SECONDS: '1', BAKE_SECONDS: '3' };

  it('keeps the new release live when the gate saw only slow answers and the old /api/ready fails too', () => {
    const r = harness(quick, '#!/bin/bash\nexit 2\n', { curl: oldNotReady });
    expect(r.result.status, r.out).toBe(4);
    expect(r.out).toContain("web-blue's /api/ready fails too");
    expect(r.out).toContain('NOT flipping back; green stays live');
  }, 45_000);

  it('flips back on slow answers when the old /api/ready answers', () => {
    const r = harness(quick, '#!/bin/bash\nexit 2\n');
    expect(r.result.status, r.out).toBe(3);
    expect(r.out).toContain('Rolled back: blue live again on 7005');
  }, 45_000);

  it('flips back on broken answers without asking the old /api/ready', () => {
    const r = harness(quick, '#!/bin/bash\nexit 1\n', { curl: oldNotReady });
    expect(r.result.status, r.out).toBe(3);
    expect(r.out).toContain('Rolled back: blue live again on 7005');
  }, 45_000);

  it('applies the same check to a bake that rolls back on slow rounds', () => {
    // Call 1 is the smoke gate; every bake round after it is slow.
    const smoke =
      '#!/bin/bash\nn=$(( $(cat "$REPO_DIR/smoke-calls" 2>/dev/null || echo 0) + 1 ))\necho "$n" > "$REPO_DIR/smoke-calls"\n[ "$n" = 1 ] && exit 0\nexit 2\n';
    const r = harness({ ...quick, BAKE_SECONDS: '10', BAKE_SOFT_FAIL_THRESHOLD: '2' }, smoke, { curl: oldNotReady });
    expect(r.result.status, r.out).toBe(4);
    expect(r.out).toContain('ROLLBACK: 2 consecutive failed rounds (slow or unreachable) during the bake');
    expect(r.out).toContain('NOT flipping back; green stays live');
  }, 45_000);
});

/**
 * A restart the policy tolerates lengthens the bake (bake_policy_restart_watch), so a crash loop slower than the bake
 * still shows its second restart before the old container is removed.
 */
describe.skipIf(process.platform !== 'linux')('hotswap bake: a restart lengthens it', () => {
  // The new container's restart count, by bake round (one inspect per round): 0 at the bake's start (the baseline), 1
  // from round 1, and 2 from round `second` (never, when 0). The first restart shows in round 1 because that is the one
  // round a 2 s bake is sure to run: on a loaded machine round 1 alone can take the whole 2 s, and the bake then ends
  // before a round 2 would have seen anything.
  const restarting = (second: number) => `#!/bin/bash
case "$*" in
  *'{{.State.Running}} {{.RestartCount}}'*)
    n=$(( $(cat "$REPO_DIR/inspects" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$REPO_DIR/inspects"
    if [ ${second} -gt 0 ] && [ "$n" -ge ${second} ]; then echo 'true 2'; else echo 'true 1'; fi ;;
  *'{{.RestartCount}}'*) echo 0 ;;
  *'{{.State.Running}}'*) echo true ;;
  *'{{.Image}}'*) echo sha256:old ;;
  *'{{.Id}}'*) echo sha256:new ;;
esac
exit 0
`;

  it('watches BAKE_RESTART_WATCH_SECONDS past a tolerated restart, then passes', () => {
    const r = harness({ BAKE_SECONDS: '2', BAKE_RESTART_WATCH_SECONDS: '4' }, undefined, { docker: restarting(0) });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toMatch(/restarted during the bake: watching it 4s more \(bake now \d+s\)/);
    expect(r.out).toContain('Bake passed.');
    // Said once, though every later round still sees the one restart.
    expect(r.out.split('watching it').length - 1).toBe(1);
  }, 45_000);

  it('rolls back a crash loop whose second restart comes after the bake would have ended', () => {
    // Round 1 sees one restart, round 3 sees the second. A 2 s bake of 1 s rounds runs at most two rounds (each sleeps
    // a full second first, and the bake ends at the first whole second 2 s past its start), however fast or loaded the
    // machine, so without the watch the bake would have ended. The watch is long enough to cover two more rounds on a
    // loaded machine; the rollback at round 3 ends the run either way.
    const r = harness({ BAKE_SECONDS: '2', BAKE_RESTART_WATCH_SECONDS: '40' }, undefined, { docker: restarting(3) });
    expect(r.result.status, r.out).toBe(3);
    expect(r.out).toContain('restarted 2x during the bake');
    // Without the watch the same release passes: the 2 s bake ends before the second restart.
    const off = harness({ BAKE_SECONDS: '2', BAKE_RESTART_WATCH_SECONDS: '0' }, undefined, { docker: restarting(3) });
    expect(off.result.status, off.out).toBe(0);
  }, 60_000);
});

// DOCKER_STUB's answers, after a line of the caller's own (logging, extra cases).
const dockerStubWith = (head: string) => `#!/bin/bash\n${head}\n${DOCKER_STUB.split('\n').slice(1).join('\n')}`;
const dockerLog = (dir: string) => (existsSync(join(dir, 'docker.log')) ? readFileSync(join(dir, 'docker.log'), 'utf8') : '');

/**
 * The flip proven by Apache's own answer. deploy/apache/rmhstudios.conf names the upstream port it routes to
 * (X-RMH-Upstream) for a loopback request carrying X-RMH-Probe; curl here plays that Apache, which reloads at once: it
 * names the port ACTIVE_CONF holds (7005, blue, before the first flip). The old container keeps serving until Apache
 * names the new port, and is stopped only after that, beside the smoke gate, once its connections have drained.
 */
describe.skipIf(process.platform !== 'linux')('hotswap flip: proven by the X-RMH-Upstream header', () => {
  // MOCK_UPSTREAM_STUCK: Apache never reloads and keeps naming that port. MOCK_UPSTREAM_STICKY=1: once Apache has named
  // the new port it keeps naming it (a flip back that never lands). MOCK_UPSTREAM_LATE=1: the reload of the flip lands
  // late: Apache names the old port while the include says the new one, and the new one only once the include has been
  // put back (the revert's reload never lands).
  const apache = `#!/bin/bash
probe=0
for a in "$@"; do [ "$a" != 'X-RMH-Probe: 1' ] || probe=1; done
[ "$probe" = 1 ] || exit 0
port=$(grep -oE '[0-9]+' "$ACTIVE_CONF" 2>/dev/null || echo 7005)
[ -z "\${MOCK_UPSTREAM_STUCK:-}" ] || port=$MOCK_UPSTREAM_STUCK
if [ "\${MOCK_UPSTREAM_LATE:-0}" = 1 ]; then
  if [ "$port" = 7015 ]; then touch "$REPO_DIR/flipped"; port=7005
  elif [ -f "$REPO_DIR/flipped" ]; then port=7015; fi
fi
if [ "\${MOCK_UPSTREAM_STICKY:-0}" = 1 ]; then
  [ "$port" != 7015 ] || touch "$REPO_DIR/sticky"
  [ ! -f "$REPO_DIR/sticky" ] || port=7015
fi
printf 'HTTP/1.1 200 OK\\r\\nX-RMH-Upstream: %s\\r\\nContent-Length: 0\\r\\n\\r\\n' "$port"
exit 0
`;
  const docker = dockerStubWith('echo "$*" >> "$REPO_DIR/docker.log"');

  it('refuses to prepare over the spare colour while Apache still routes to it', () => {
    // An earlier flip's revert was never confirmed: ACTIVE_CONF says blue (7005), Apache serves green (7015).
    const r = harness({ BAKE_SECONDS: '0', MOCK_UPSTREAM_STUCK: '7015' }, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(1);
    expect(r.out).toContain('Apache routes to 7015 (rmhstudios-prod-web-green)');
    expect(dockerLog(r.dir)).not.toContain('rm -f rmhstudios-prod-web-green');
    expect(dockerLog(r.dir)).not.toContain('run -d');
  }, 45_000);

  it('moves traffic on the header, before the old container stops, then stops it as the rollback target', () => {
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Apache confirmed routing to green (X-RMH-Upstream: 7015)');
    expect(r.out).not.toContain('Verifying flip: stopping');
    const lines = r.out.split('\n');
    const moved = lines.indexOf('::deploy-event::traffic-moved');
    const stopped = lines.findIndex((l) => l.includes('Stopped rmhstudios-prod-web-blue; kept as the rollback target.'));
    expect(moved).toBeGreaterThan(-1);
    expect(stopped).toBeGreaterThan(moved);
    expect(dockerLog(r.dir)).toContain('stop rmhstudios-prod-web-blue');
    expect(r.out).toMatch(/^::deploy-event::smoke-gate-passed$/m);
  }, 45_000);

  it('puts the include back, never stopping the old container, when Apache does not reload', () => {
    const r = harness({ BAKE_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1', MOCK_UPSTREAM_STUCK: '7005' }, undefined, {
      curl: apache,
      docker,
    });
    expect(r.result.status, r.out).toBe(1);
    expect(r.out).toContain('Apache still names upstream 7005');
    expect(r.out).not.toContain('traffic-moved');
    expect(dockerLog(r.dir)).not.toContain('stop rmhstudios-prod-web-blue');
    expect(dockerLog(r.dir)).toContain('rm -f rmhstudios-prod-web-green');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7005');
  }, 45_000);

  it('keeps both containers and pages a human when Apache does not name the old port again after the revert', () => {
    // The reload unit (external mode) lands the flip only after the wait for it gave up, and not the revert.
    const env = { BAKE_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1', MOCK_UPSTREAM_LATE: '1', HOTSWAP_RELOADER: 'external' };
    const r = harness(env, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(4);
    expect(r.out).toContain('Apache names upstream 7015, not 7005, after the revert');
    expect(r.out).toMatch(/^::deploy-event::flip-revert-unproven$/m);
    expect(r.out).not.toContain('traffic-moved');
    // Apache may still route to the new container: it is not removed, and the old one never stopped.
    const calls = dockerLog(r.dir);
    expect(calls).toContain('update --restart unless-stopped rmhstudios-prod-web-green');
    expect(calls.slice(calls.indexOf('update --restart'))).not.toContain('rm -f rmhstudios-prod-web-green');
    expect(calls).not.toContain('stop rmhstudios-prod-web-blue');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7005');
  }, 45_000);

  it('proves the flip by stopping the old container while the vhost does not name its upstream', () => {
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { docker });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Apache does not name its upstream');
    expect(r.out).toContain('Verifying flip: stopping rmhstudios-prod-web-blue');
    // HOTSWAP_HEADER_PROOF=0 keeps the old proof even where the header answers, and does not mention it.
    const off = harness({ BAKE_SECONDS: '0', HOTSWAP_HEADER_PROOF: '0' }, undefined, { curl: apache, docker });
    expect(off.result.status, off.out).toBe(0);
    expect(off.out).toContain('Verifying flip: stopping rmhstudios-prod-web-blue');
    expect(off.out).not.toContain('does not name its upstream');
  }, 45_000);

  it('drains the old container by its connections, not a fixed wait', () => {
    // Two looks see a connection on the old port, then none.
    const ss = `#!/bin/bash
n=$(( $(cat "$REPO_DIR/ss-calls" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$REPO_DIR/ss-calls"
[ "$n" -gt 2 ] || echo 'ESTAB 0 0 127.0.0.1:7005 127.0.0.1:50000'
exit 0
`;
    const t0 = Date.now();
    const r = harness({ BAKE_SECONDS: '0', DRAIN_SECONDS: '20' }, undefined, { curl: apache, docker, ss });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('rmhstudios-prod-web-blue drained (no connections on 7005)');
    expect(Date.now() - t0).toBeLessThan(15_000);
  }, 45_000);

  it('probes the path the vhost answers itself, so a slow new container cannot read as a flip that did not land', () => {
    const recording = apache.replace('probe=0', 'printf \'%s\\n\' "${@: -1}" >> "$REPO_DIR/curl-urls"\nprobe=0');
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { curl: recording, docker });
    expect(r.result.status, r.out).toBe(0);
    const urls = readFileSync(join(r.dir, 'curl-urls'), 'utf8');
    expect(urls).toContain('http://127.0.0.1/__rmh-upstream');
    expect(urls).not.toContain('http://127.0.0.1/api/ready');
    // The vhost answers that path itself, before the catch-all proxy, with the header on its own 204.
    const vhost = readFileSync(resolve('deploy/apache/rmhstudios.conf'), 'utf8');
    const excluded = vhost.indexOf('ProxyPass /__rmh-upstream !');
    expect(excluded).toBeGreaterThan(-1);
    expect(vhost).toContain('Redirect 204 /__rmh-upstream');
    expect(excluded).toBeLessThan(vhost.indexOf('ProxyPass / http://localhost:${WEB_UPSTREAM_PORT}/'));
  }, 45_000);

  it('says a rollback has started before it moves traffic back, and prints the new logs only after', () => {
    const logging = dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$1" in logs) echo 'new container crash line'; exit 0 ;; esac`);
    const quick = { BAKE_SECONDS: '0', GATE_BUDGET_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1' };
    const r = harness(quick, '#!/bin/bash\nexit 1\n', { curl: apache, docker: logging });
    expect(r.result.status, r.out).toBe(3);
    const lines = r.result.stdout.split('\n');
    const started = lines.indexOf('::deploy-event::rollback-started');
    const back = lines.findIndex((l) => l.includes('Rolled back: blue live again on 7005'));
    const logLine = lines.findIndex((l) => l.includes('new> new container crash line'));
    expect(started).toBeGreaterThan(-1);
    expect(back).toBeGreaterThan(started);
    expect(lines.indexOf('::deploy-event::rolledback')).toBeGreaterThan(started);
    expect(logLine, 'the logs come after traffic is back').toBeGreaterThan(back);
  }, 45_000);

  it('proves the flip back by the header too, and leaves the new release live when Apache does not move back', () => {
    const quick = { BAKE_SECONDS: '0', GATE_BUDGET_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1' };
    const back = harness(quick, '#!/bin/bash\nexit 1\n', { curl: apache, docker });
    expect(back.result.status, back.out).toBe(3);
    expect(back.out).toContain('Rolled back: blue live again on 7005');
    const stuck = harness({ ...quick, MOCK_UPSTREAM_STICKY: '1' }, '#!/bin/bash\nexit 1\n', { curl: apache, docker });
    expect(stuck.result.status, stuck.out).toBe(4);
    expect(stuck.out).toContain('Apache still names upstream 7015, not 7005, after the rollback flip');
    // The new container, which Apache still routes to, is not removed after the old one is started again.
    const calls = dockerLog(stuck.dir);
    expect(calls).toContain('start rmhstudios-prod-web-blue');
    expect(calls.slice(calls.indexOf('start rmhstudios-prod-web-blue'))).not.toContain('rm -f rmhstudios-prod-web-green');
  }, 45_000);
});

/**
 * `prepare` starts and warms the new container and touches nothing else; `flip` moves traffic to it, after checking
 * that it is the container it would start now, and prepares again when it is not; `discard` removes what prepare left
 * for this release only.
 */
describe.skipIf(process.platform !== 'linux')('hotswap prepare, flip and discard', () => {
  const envHash = (pools = '|||') => createHash('sha256').update(pools).digest('hex').slice(0, 16);
  // The prepared container, as `flip` inspects it: "<running>|<image>|<release label>|<pool settings hash>".
  const docker = (prepared: string) =>
    dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$*" in
  *io.rmh.prepare-env*) echo '${prepared}'; exit 0 ;;
  *io.rmh.release-id*) echo "\${MOCK_RELEASE_LABEL:-}"; exit 0 ;;
esac`);

  it('prepare starts the new container, labelled, and leaves Apache, the old container and the restart policy alone', () => {
    const r = harness({ DEPLOY_RELEASE_ID: 'release-1' }, undefined, { docker: docker('') }, ['prepare']);
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Prepared rmhstudios-prod-web-green on 7015; blue still live on 7005');
    const calls = dockerLog(r.dir);
    expect(calls).toContain('run -d --no-deps --name rmhstudios-prod-web-green --label io.rmh.release-id=release-1');
    expect(calls).toContain(`--label io.rmh.prepare-env=${envHash()}`);
    expect(calls).not.toContain('update --restart');
    expect(calls).not.toContain('stop ');
    expect(existsSync(join(r.dir, 'active.conf'))).toBe(false);
    expect(r.out).not.toContain('::deploy-event::');
  }, 45_000);

  it('flip uses the prepared container when it is the one it would start now', () => {
    const r = harness(
      { BAKE_SECONDS: '0', DEPLOY_RELEASE_ID: 'release-1' },
      undefined,
      { docker: docker(`true|sha256:new|release-1|${envHash()}`) },
      ['flip'],
    );
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Flipping to rmhstudios-prod-web-green, prepared earlier on 7015');
    const calls = dockerLog(r.dir);
    expect(calls).not.toContain('run -d');
    expect(calls).toContain('update --restart unless-stopped rmhstudios-prod-web-green');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7015');
  }, 45_000);

  it('flip prepares again when the pool sizes, the image or the release differ, or the container stopped', () => {
    const cases: Array<[string, string, Record<string, string>]> = [
      [`true|sha256:new|release-1|${envHash()}`, 'the pool sizes changed', { DATABASE_POOL_SIZE: '6' }],
      [`true|sha256:other|release-1|${envHash()}`, 'runs another image', {}],
      [`true|sha256:new|release-0|${envHash()}`, 'was prepared for release-0', {}],
      [`false|sha256:new|release-1|${envHash()}`, 'is not running', {}],
    ];
    for (const [prepared, why, env] of cases) {
      const r = harness(
        { BAKE_SECONDS: '0', DEPLOY_RELEASE_ID: 'release-1', ...env },
        undefined,
        { docker: docker(prepared) },
        ['flip'],
      );
      expect(r.result.status, r.out).toBe(0);
      expect(r.out).toContain('Preparing rmhstudios-prod-web-green again before the flip:');
      expect(r.out).toContain(why);
      expect(dockerLog(r.dir)).toContain('run -d --no-deps --name rmhstudios-prod-web-green');
    }
  }, 60_000);

  it('prepare stopped with TERM during its compose run lets the run finish, then removes the container it started', async () => {
    // `compose run` takes a moment; once it has returned, the container exists and carries this release's label.
    const slowRun = dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$*" in
  *'compose '*' run -d '*) touch "$REPO_DIR/run-started"; sleep 1.5; touch "$REPO_DIR/created"; exit 0 ;;
  *io.rmh.release-id*) [ ! -f "$REPO_DIR/created" ] || echo release-1; exit 0 ;;
esac`);
    const { dir, command, options } = harnessCommand(
      { DEPLOY_RELEASE_ID: 'release-1' },
      '#!/bin/bash\nexit 0\n',
      { docker: slowRun },
      ['prepare'],
    );
    const child = spawn(command[0]!, command.slice(1), { ...options, stdio: ['ignore', 'pipe', 'pipe'] });
    children.push(child);
    let out = '';
    child.stdout!.on('data', (d) => (out += d));
    child.stderr!.on('data', (d) => (out += d));
    const ended = new Promise<number | null>((done) => child.on('exit', (code) => done(code)));
    for (let i = 0; i < 200 && !existsSync(join(dir, 'run-started')); i++) await new Promise((r) => setTimeout(r, 25));
    expect(existsSync(join(dir, 'run-started')), out).toBe(true);
    child.kill('SIGTERM');
    expect(await ended, out).toBe(143);
    expect(existsSync(join(dir, 'created'))).toBe(true);
    const calls = dockerLog(dir).trim().split('\n');
    expect(calls.at(-1)).toBe('rm -f rmhstudios-prod-web-green');
    expect(calls.findIndex((c) => c.includes(' run -d '))).toBeLessThan(calls.length - 1);
    expect(dockerLog(dir)).not.toMatch(/(rm -f|stop) rmhstudios-prod-web-blue/);
    expect(out).toContain('Stopped before the flip: removed rmhstudios-prod-web-green; blue stays live.');
    expect(out).not.toContain('is healthy');
  }, 45_000);

  it('discard removes only the container prepared for this release', () => {
    const env = { DEPLOY_RELEASE_ID: 'release-1' };
    const own = harness({ ...env, MOCK_RELEASE_LABEL: 'release-1' }, undefined, { docker: docker('') }, ['discard']);
    expect(own.result.status, own.out).toBe(0);
    expect(dockerLog(own.dir)).toContain('rm -f rmhstudios-prod-web-green');
    expect(dockerLog(own.dir)).not.toContain('blue');
    const other = harness({ ...env, MOCK_RELEASE_LABEL: 'release-0' }, undefined, { docker: docker('') }, ['discard']);
    expect(other.result.status, other.out).toBe(0);
    expect(dockerLog(other.dir)).not.toContain('rm -f');
  }, 45_000);
});
