import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, harness } from './hotswap-harness';

// The real deploy/hotswap-web.sh (./hotswap-harness.ts): what the rollback does with the kind of evidence, and a
// restart that lengthens the bake.
afterEach(cleanup);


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
