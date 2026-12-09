import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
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

function harness(
  env: Record<string, string>,
  smoke = '#!/bin/bash\nexit "${MOCK_SMOKE_RC:-0}"\n',
  stubs: { curl?: string; docker?: string } = {},
) {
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
  const result = spawnSync('/bin/bash', [join(dir, 'deploy/hotswap-web.sh')], {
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
    encoding: 'utf8',
    timeout: 40_000,
  });
  return { dir, result, out: result.stdout + result.stderr };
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
  // The new container's restart count, by bake round (one inspect per round): 0 in round 1, 1 from round 2, and 2 from
  // round `second` (never, when 0).
  const restarting = (second: number) => `#!/bin/bash
case "$*" in
  *'{{.State.Running}} {{.RestartCount}}'*)
    n=$(( $(cat "$REPO_DIR/inspects" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$REPO_DIR/inspects"
    if [ ${second} -gt 0 ] && [ "$n" -ge ${second} ]; then echo 'true 2'; elif [ "$n" -ge 2 ]; then echo 'true 1'; else echo 'true 0'; fi ;;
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
    // Round 1 sees no restart, round 2 sees one (the bake would end after it), round 5 sees the second. The watch is
    // long enough to cover three rounds on a loaded machine; the rollback at round 5 ends the run either way.
    const r = harness({ BAKE_SECONDS: '2', BAKE_RESTART_WATCH_SECONDS: '40' }, undefined, { docker: restarting(5) });
    expect(r.result.status, r.out).toBe(3);
    expect(r.out).toContain('restarted 2x during the bake');
    // Without the watch the same release passes: the 2 s bake ends before the second restart.
    const off = harness({ BAKE_SECONDS: '2', BAKE_RESTART_WATCH_SECONDS: '0' }, undefined, { docker: restarting(5) });
    expect(off.result.status, off.out).toBe(0);
  }, 60_000);
});
