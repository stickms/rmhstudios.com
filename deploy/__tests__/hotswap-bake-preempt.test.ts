import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, PARENT, CHILD, harness, queuedDeploy, shipped } from './hotswap-harness';

/**
 * The real deploy/hotswap-web.sh through a flip and a bake (./hotswap-harness.ts): the bake ends early as a PASS only
 * while a push of a commit that descends from the one this deploy shipped waits in deploy.sh's queue file, and runs
 * in full otherwise. The rollback and restart cases are in hotswap-rollback.test.ts, the flip in
 * hotswap-flip-header.test.ts and prepare in hotswap-prepare.test.ts, so the files run side by side.
 */
afterEach(cleanup);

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
