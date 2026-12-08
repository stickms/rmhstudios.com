import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';

/**
 * deploy/bake-policy.sh decides whether the bake rolls the new web container back. The
 * point of the policy is NOT rolling back a healthy release that is merely slow, so the
 * tests are mostly about what it tolerates, and a few about what it must still catch.
 */
function run(script: string, env: Record<string, string> = {}) {
  const result = spawnSync('/bin/bash', ['-c', `. ${resolve('deploy/bake-policy.sh')}\nbake_policy_init\n${script}`], {
    env: { PATH: '/usr/bin:/bin', ...env },
    encoding: 'utf8',
    timeout: 10_000,
  });
  return { status: result.status, out: result.stdout.trim(), err: result.stderr };
}

// probes: [smoke rc, seconds since the bake began] in order; prints "ok" or the rollback reason of the first that trips.
const probes = (rounds: Array<[number, number]>, env: Record<string, string> = {}) =>
  run(
    `for r in ${rounds.map(([rc, t]) => `"${rc}:${t}"`).join(' ')}; do\n` +
      `  bake_policy_probe "\${r%%:*}" "\${r##*:}" || { echo "ROLLBACK: $BAKE_REASON"; exit 0; }\n` +
      `done; echo ok`,
    env,
  );

describe.skipIf(process.platform === 'win32')('bake policy: smoke probes', () => {
  it('ignores failures in the startup grace window, however many', () => {
    const rounds: Array<[number, number]> = Array.from({ length: 4 }, (_, i) => [1, i * 20]);
    expect(probes(rounds).out).toBe('ok'); // 0, 20, 40, 60 s: all inside the 90 s grace
  });

  it('rolls back after 3 broken rounds in a row once past the grace window', () => {
    const r = probes([[1, 100], [1, 120], [1, 140]]);
    expect(r.out).toBe('ROLLBACK: 3 consecutive broken responses during the bake');
  });

  it('does not roll back on a few slow rounds, which are about the host as much as the release', () => {
    expect(probes(Array.from({ length: 8 }, (_, i): [number, number] => [2, 100 + i * 20])).out).toBe('ok');
  });

  it('rolls back on slow rounds that never end (9 in a row by default)', () => {
    const r = probes(Array.from({ length: 9 }, (_, i): [number, number] => [2, 100 + i * 20]));
    expect(r.out).toBe('ROLLBACK: 9 consecutive failed rounds (slow or unreachable) during the bake');
  });

  it('a good round resets both streaks', () => {
    expect(probes([[1, 100], [1, 120], [0, 140], [1, 160], [1, 180]]).out).toBe('ok');
  });

  it('a slow round breaks a broken streak (the failures were not all the release)', () => {
    expect(probes([[1, 100], [1, 120], [2, 140], [1, 160]]).out).toBe('ok');
  });

  it('honours the thresholds from the environment', () => {
    const r = probes([[1, 10], [1, 20]], { BAKE_GRACE_SECONDS: '0', BAKE_FAIL_THRESHOLD: '2' });
    expect(r.out).toBe('ROLLBACK: 2 consecutive broken responses during the bake');
  });
});

describe.skipIf(process.platform === 'win32')('bake policy: the container itself', () => {
  const container = (rounds: Array<[string, number]>, restarts0 = 0) =>
    run(
      `for r in ${rounds.map(([running, n]) => `"${running}:${n}"`).join(' ')}; do\n` +
        `  bake_policy_container "\${r%%:*}" "\${r##*:}" ${restarts0} || { echo "ROLLBACK: $BAKE_REASON"; exit 0; }\n` +
        `done; echo ok`,
    );

  it('tolerates one restart if the container is running again (an OOM kill is not a bad release)', () => {
    expect(container([['true', 0], ['true', 1], ['true', 1]]).out).toBe('ok');
  });

  it('rolls back a crash loop (a second restart)', () => {
    expect(container([['true', 1], ['true', 2]]).out).toContain('restarted 2x during the bake');
  });

  it('retries a container seen down once, and rolls back when it is down twice in a row', () => {
    expect(container([['false', 0], ['true', 1]]).out).toBe('ok');
    expect(container([['false', 0], ['false', 1]]).out).toContain('down in 2 consecutive rounds');
  });

  it('does not invent a restart from a baseline it could not read', () => {
    const r = run(`bake_policy_container true 5 "" && echo ok`);
    expect(r.out).toBe('ok');
  });
});

/**
 * bake_policy_preempt: a newer release waiting for the deploy lock may end the bake early, as a pass. It must only
 * ever shorten a bake that has been clean: never one inside its minimum, never after any failed round past the grace
 * window (even one an OK round followed), never with a failure streak open or a restart seen.
 */
describe.skipIf(process.platform === 'win32')('bake policy: cutting the bake short for a waiting release', () => {
  // rounds: [smoke rc, seconds since the bake began]; then asks the preempt decision with `waiting`.
  const decide = (rounds: Array<[number, number]>, waiting: 0 | 1, env: Record<string, string> = {}, extra = '') =>
    run(
      `${extra}\nlast=0\nfor r in ${rounds.map(([rc, t]) => `"${rc}:${t}"`).join(' ')}; do\n` +
        `  bake_policy_probe "\${r%%:*}" "\${r##*:}" || { echo "ROLLBACK: $BAKE_REASON"; exit 0; }\n` +
        `  last="\${r%%:*}"; t="\${r##*:}"\n` +
        `done\n` +
        `if bake_policy_preempt ${waiting} "$t" "$last"; then echo "CUT: $BAKE_REASON"; else echo keep; fi`,
      env,
    ).out;
  const clean = (until: number): Array<[number, number]> =>
    Array.from({ length: Math.floor(until / 20) }, (_, i): [number, number] => [0, (i + 1) * 20]);

  it('defaults its minimum to the grace window plus two probe intervals (130 s)', () => {
    expect(run('echo "$BAKE_PREEMPT_MIN_SECONDS"').out).toBe('130');
    expect(run('echo "$BAKE_PREEMPT_MIN_SECONDS"', { BAKE_GRACE_SECONDS: '60', BAKE_INTERVAL: '10' }).out).toBe('80');
  });

  it('ends a clean bake once a newer release waits and the minimum has passed', () => {
    expect(decide(clean(140), 1)).toBe('CUT: a newer release is waiting');
  });

  it('keeps baking when nothing is waiting, however clean', () => {
    expect(decide(clean(280), 0)).toBe('keep');
  });

  it('keeps baking before the minimum, even with a release waiting', () => {
    expect(decide(clean(120), 1)).toBe('keep');
  });

  it('keeps baking when the last round failed', () => {
    expect(decide([...clean(120), [2, 140]], 1)).toBe('keep');
  });

  it('keeps baking after any counted failure, even one an OK round has since followed', () => {
    // An OK round resets the rollback streaks, but the bake has not proved itself: a full bake would still be watching.
    expect(decide([...clean(120), [1, 140], [0, 160]], 1)).toBe('keep');
    expect(decide([...clean(120), [2, 140], [0, 160], [0, 180], [0, 200], [0, 220], [0, 240], [0, 260]], 1)).toBe(
      'keep',
    );
    // Failed at 100 s and 120 s, after the 90 s grace, and passed once at 140 s.
    expect(decide([[0, 20], [0, 40], [0, 60], [0, 80], [1, 100], [1, 120], [0, 140]], 1)).toBe('keep');
  });

  it('ignores a failure inside the grace window, which was not counted', () => {
    expect(decide([[2, 20], [0, 40], [0, 60], [0, 80], [0, 100], [0, 120], [0, 140]], 1)).toBe(
      'CUT: a newer release is waiting',
    );
    expect(run('bake_policy_probe 2 20; bake_policy_probe 1 40; echo "$BAKE_COUNTED_FAILS"').out).toBe('0');
  });

  it('counts every failed round past the grace window and never resets the count', () => {
    expect(
      run('for r in 2:80 1:100 0:120 2:140 0:160; do bake_policy_probe "${r%%:*}" "${r##*:}"; done; echo "$BAKE_COUNTED_FAILS"')
        .out,
    ).toBe('2');
    // bake_policy_init starts each bake from zero.
    expect(run('bake_policy_probe 1 100; bake_policy_init; echo "$BAKE_COUNTED_FAILS"').out).toBe('0');
  });

  it('keeps baking once the container restarted or was seen down, which a full bake would still be watching', () => {
    expect(decide(clean(140), 1, {}, 'bake_policy_container true 1 0')).toBe('keep');
    expect(decide(clean(140), 1, {}, 'bake_policy_container false 0 0')).toBe('keep');
    expect(decide(clean(140), 1, {}, 'bake_policy_container false 0 0; bake_policy_container true 0 0')).toBe(
      'CUT: a newer release is waiting',
    );
  });

  it('BAKE_PREEMPT=0 always runs the full bake', () => {
    expect(decide(clean(280), 1, { BAKE_PREEMPT: '0' })).toBe('keep');
  });
});

describe.skipIf(process.platform !== 'linux')('bake policy: is a newer release waiting?', () => {
  const dirs: string[] = [];
  afterAll(() => {
    for (const d of dirs) rmSync(d, { recursive: true, force: true });
  });
  const queue = (content: string) => {
    const dir = mkdtempSync(join(tmpdir(), 'rmh-bake-queue-'));
    dirs.push(dir);
    const file = join(dir, 'queue');
    writeFileSync(file, content);
    return file;
  };
  const waiting = (file: string, self = '1') =>
    run(`bake_newer_release_waiting ${file} ${self} && echo waiting || echo none`).out;

  it('sees a live deploy.sh queued behind this one', () => {
    // A stand-in for the queued deploy: argv[0] says deploy.sh, as `bash /…/deploy.sh production <sha>` does.
    const queued = spawn('/bin/bash', ['-c', 'exec -a deploy.sh sleep 30'], { stdio: 'ignore' });
    try {
      expect(waiting(queue(`${queued.pid}\n`))).toBe('waiting');
      // …but not itself.
      expect(waiting(queue(`${queued.pid}\n`), String(queued.pid))).toBe('none');
    } finally {
      queued.kill();
    }
  });

  it('ignores a dead PID, a PID reused by another program, garbage and a missing file', () => {
    const other = spawn('/bin/sleep', ['30'], { stdio: 'ignore' });
    try {
      expect(waiting(queue(`${other.pid}\n`))).toBe('none');
    } finally {
      other.kill();
    }
    expect(waiting(queue('999999999\n'))).toBe('none');
    expect(waiting(queue('not-a-pid\n'))).toBe('none');
    expect(waiting(join(tmpdir(), 'rmh-no-such-queue-file'))).toBe('none');
    expect(run(`bake_newer_release_waiting "" 1 && echo waiting || echo none`).out).toBe('none');
  });
});
