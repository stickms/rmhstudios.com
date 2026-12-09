import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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

/**
 * The scenarios below test the policy's mechanics, and their times are written for a 90 s startup grace and 9 slow
 * rounds, so they pass those explicitly. The shipped defaults (sized for the 2-minute bake) are pinned in their own
 * test at the end.
 */
const SCENARIO = { BAKE_GRACE_SECONDS: '90', BAKE_SOFT_FAIL_THRESHOLD: '9' };

// probes: [smoke rc, seconds since the bake began] in order; prints "ok" or the rollback reason of the first that trips.
const probes = (rounds: Array<[number, number]>, env: Record<string, string> = {}) =>
  run(
    `for r in ${rounds.map(([rc, t]) => `"${rc}:${t}"`).join(' ')}; do\n` +
      `  bake_policy_probe "\${r%%:*}" "\${r##*:}" || { echo "ROLLBACK: $BAKE_REASON"; exit 0; }\n` +
      `done; echo ok`,
    { ...SCENARIO, ...env },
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

  it('rolls back on slow rounds that never end (9 in a row here)', () => {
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

  it('lengthens the bake once, from the round that first sees a tolerated restart', () => {
    const watch = (script: string) => run(`${script}\nbake_policy_restart_watch 1120 "$now" && echo "until $BAKE_WATCH_END" || echo same`);
    expect(watch('now=1050; bake_policy_container true 0 0').out).toBe('same'); // no restart: nothing to watch
    expect(watch('now=1050; bake_policy_container true 1 0').out).toBe('until 1350'); // 300 s after the round that saw it
    expect(watch('now=1050; bake_policy_container true 1 0; bake_policy_restart_watch 1120 1040 >/dev/null').out).toBe('same'); // once
    expect(watch('now=800; bake_policy_container true 1 0').out).toBe('same'); // the bake already runs past 800 + 300
    expect(watch('now=1050; bake_policy_container true 1 0').out).toBe('until 1350');
    expect(run('echo "$BAKE_RESTART_WATCH_SECONDS"').out).toBe('300');
  });
});

describe.skipIf(process.platform === 'win32')('bake policy: what kind of evidence called the rollback', () => {
  const kind = (script: string) => run(`${script}\necho "$BAKE_REASON_KIND"`, { BAKE_GRACE_SECONDS: '0' }).out;

  it('is soft when only slow or unreachable rounds called it, which a shared dependency explains too', () => {
    expect(kind('for t in 1 2 3 4; do bake_policy_probe 2 $t; done')).toBe('soft');
  });

  it('is hard when a broken round is in the streak, or the broken threshold or the container called it', () => {
    expect(kind('for rc in 2 1 2 2; do bake_policy_probe $rc 5; done')).toBe('hard');
    expect(kind('for t in 1 2 3; do bake_policy_probe 1 $t; done')).toBe('hard');
    expect(kind('bake_policy_container true 2 0')).toBe('hard');
    expect(kind('bake_policy_container false 0 0; bake_policy_container false 0 0')).toBe('hard');
  });

  it('forgets a broken round once an OK one ends its streak', () => {
    expect(kind('bake_policy_probe 1 1; bake_policy_probe 0 2; for t in 3 4 5 6; do bake_policy_probe 2 $t; done')).toBe('soft');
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
      { ...SCENARIO, ...env },
    ).out;
  const clean = (until: number): Array<[number, number]> =>
    Array.from({ length: Math.floor(until / 20) }, (_, i): [number, number] => [0, (i + 1) * 20]);

  it('sets its minimum to the grace window plus two probe intervals', () => {
    expect(run('echo "$BAKE_PREEMPT_MIN_SECONDS"', SCENARIO).out).toBe('130');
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
    expect(run('bake_policy_probe 2 20; bake_policy_probe 1 40; echo "$BAKE_COUNTED_FAILS"', SCENARIO).out).toBe('0');
  });

  it('counts every failed round past the grace window and never resets the count', () => {
    expect(
      run('for r in 2:80 1:100 0:120 2:140 0:160; do bake_policy_probe "${r%%:*}" "${r##*:}"; done; echo "$BAKE_COUNTED_FAILS"', SCENARIO)
        .out,
    ).toBe('2');
    // bake_policy_init starts each bake from zero.
    expect(run('bake_policy_probe 1 100; bake_policy_init; echo "$BAKE_COUNTED_FAILS"', SCENARIO).out).toBe('0');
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

/**
 * bake_newer_release_waiting: the lock holder cuts its bake short only for the request that runs next and is sure to
 * replace it, a push of a commit that descends from the one it shipped. A real git repository: `origin` has the
 * history A - B - C and an unrelated root U; the deploy's clones stop at B, so C and U must be fetched.
 */
describe.skipIf(process.platform !== 'linux')('bake policy: is a newer release waiting?', () => {
  const dirs: string[] = [];
  const children: ChildProcess[] = [];
  afterAll(() => {
    for (const c of children) c.kill();
    for (const d of dirs) rmSync(d, { recursive: true, force: true });
  });
  const root = mkdtempSync(join(tmpdir(), 'rmh-bake-gate-'));
  dirs.push(root);
  const git = (cwd: string, ...args: string[]) => {
    const r = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], {
      cwd,
      encoding: 'utf8',
    });
    if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
    return r.stdout.trim();
  };
  const origin = join(root, 'origin');
  mkdirSync(origin);
  git(origin, 'init', '-q', '-b', 'main');
  const commit = (msg: string) => {
    git(origin, 'commit', '-q', '--allow-empty', '-m', msg);
    return git(origin, 'rev-parse', 'HEAD');
  };
  const A = commit('a');
  const B = commit('b');
  git(root, 'clone', '-q', origin, 'clone');
  const clone = join(root, 'clone');
  // A second clone at B whose origin is gone: a commit it lacks cannot be fetched.
  git(root, 'clone', '-q', origin, 'offline');
  const offline = join(root, 'offline');
  git(offline, 'remote', 'set-url', 'origin', join(root, 'no-such-origin'));
  const C = commit('c');
  git(origin, 'checkout', '-q', '--orphan', 'other');
  const U = commit('unrelated');
  git(origin, 'checkout', '-q', 'main');
  // Counts the fetches.
  const wrapper = join(root, 'git-wrapper');
  writeFileSync(wrapper, `#!/bin/bash\n[ "$3" != fetch ] || echo fetch >> ${root}/fetches\nexec git "$@"\n`, { mode: 0o755 });

  // A stand-in for the waiting deploy: argv[0] says deploy.sh, as `bash /…/deploy.sh production <sha>` does.
  const deploy = () => {
    const p = spawn('/bin/bash', ['-c', 'exec -a deploy.sh sleep 60'], { stdio: 'ignore' });
    children.push(p);
    return String(p.pid);
  };
  const waiter = deploy();
  // Line 4: the waiter's lock deadline, a full lock wait (2700 s) from now.
  const at = (secondsFromNow: number) => String(Math.floor(Date.now() / 1000) + secondsFromNow);
  const T = at(2700);
  let n = 0;
  const queue = (content: string) => {
    const file = join(root, `queue-${n++}`);
    writeFileSync(file, content);
    return file;
  };
  // The verdict, then why a live waiter did not count. `calls` asks that many times in one shell (the cache).
  const ask = (file: string, holder: string, opts: { self?: string; repo?: string; calls?: number } = {}) =>
    run(
      Array.from(
        { length: opts.calls ?? 1 },
        () =>
          `if bake_newer_release_waiting ${file} ${opts.self ?? '1'} "${holder}" ${opts.repo ?? clone}; then echo waiting; else echo "none|$BAKE_WAITER_NOTE"; fi`,
      ).join('\n'),
      { GIT_BIN: wrapper },
    ).out;
  const fetches = () => (existsSync(join(root, 'fetches')) ? readFileSync(join(root, 'fetches'), 'utf8').split('\n').length - 1 : 0);

  it('cuts the bake for a push of a descendant commit, fetching it once if the clone lacks it', () => {
    const before = fetches();
    expect(ask(queue(`${waiter}\n${C}\npush\n${T}\n`), B, { calls: 3 })).toBe('waiting\nwaiting\nwaiting');
    expect(fetches() - before).toBe(1);
    // In the clone already: no fetch at all.
    expect(ask(queue(`${waiter}\n${B}\npush\n${T}\n`), A)).toBe('waiting');
    expect(fetches() - before).toBe(1);
  });

  it('runs the full bake for a late push of an older commit, the same commit, or an unrelated one', () => {
    expect(ask(queue(`${waiter}\n${A}\npush\n${T}\n`), B)).toMatch(/^none\|the waiting \w+ does not descend from/);
    expect(ask(queue(`${waiter}\n${B}\npush\n${T}\n`), B)).toBe('none|the waiting request is for this same commit');
    expect(ask(queue(`${waiter}\n${U}\npush\n${T}\n`), B)).toMatch(/^none\|the waiting \w+ does not descend from/);
  });

  it('runs the full bake when the waiting commit is not in the clone and cannot be fetched, and asks only once', () => {
    const before = fetches();
    expect(ask(queue(`${waiter}\n${C}\npush\n${T}\n`), B, { repo: offline, calls: 2 })).toMatch(
      /^none\|the waiting \w+ does not descend from .*\nnone\|/,
    );
    expect(fetches() - before).toBe(1);
    // A commit that exists nowhere.
    expect(ask(queue(`${waiter}\n${'e'.repeat(40)}\npush\n${T}\n`), B)).toMatch(/^none\|.*could not be fetched/);
  });

  it('runs the full bake for a rollback, a branch-tip run, an old one-line queue file or an unknown holder commit', () => {
    expect(ask(queue(`${waiter}\n${C}\nrollback\n${T}\n`), B)).toBe('none|the waiting request is a rollback, not a push');
    expect(ask(queue(`${waiter}\n\npush\n${T}\n`), B)).toBe('none|the waiting request names no commit: a branch-tip run');
    expect(ask(queue(`${waiter}\n`), B)).toMatch(/^none\|the waiting request is a request of unknown kind/);
    expect(ask(queue(`${waiter}\n${C.slice(0, 12)}\npush\n${T}\n`), B)).toMatch(/^none\|the waiting request names no commit/);
    expect(ask(queue(`${waiter}\n${C}\npush\n${T}\n`), '')).toBe("none|this deploy's commit is unknown");
  });

  it('runs the full bake for a waiter whose lock wait runs out before this deploy may finish, or is unknown', () => {
    // 900 s by default: a waiter that would give up on the lock during this deploy's health checks never ships.
    expect(ask(queue(`${waiter}\n${C}\npush\n${at(600)}\n`), B)).toBe(
      'none|the waiting request gives up on the lock in less than the 900s this deploy may still need',
    );
    expect(ask(queue(`${waiter}\n${C}\npush\n${at(-5)}\n`), B)).toMatch(/^none\|the waiting request gives up/);
    expect(ask(queue(`${waiter}\n${C}\npush\n${at(1000)}\n`), B)).toBe('waiting');
    // A three-line entry (no deadline) or a garbled one.
    expect(ask(queue(`${waiter}\n${C}\npush\n`), B)).toBe("none|the waiting request's lock deadline is unknown");
    expect(ask(queue(`${waiter}\n${C}\npush\nsoon\n`), B)).toBe("none|the waiting request's lock deadline is unknown");
    // The margin is configurable, and checked on every call although the ancestry verdict is cached.
    expect(
      run(
        `f=${queue(`${waiter}\n${C}\npush\n${at(400)}\n`)}\n` +
          `bake_newer_release_waiting $f 1 ${B} ${clone} && echo waiting || echo none\n` +
          `BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS=300\n` +
          `bake_newer_release_waiting $f 1 ${B} ${clone} && echo waiting || echo none`,
      ).out,
    ).toBe('none\nwaiting');
  });

  it('ignores this deploy itself, a dead PID, a PID reused by another program, garbage and a missing file', () => {
    expect(ask(queue(`${waiter}\n${C}\npush\n${T}\n`), B, { self: waiter })).toBe('none|');
    expect(ask(queue(`999999999\n${C}\npush\n${T}\n`), B)).toBe('none|');
    const other = spawn('/bin/sleep', ['30'], { stdio: 'ignore' });
    children.push(other);
    expect(ask(queue(`${other.pid}\n${C}\npush\n${T}\n`), B)).toBe('none|');
    expect(ask(queue('not-a-pid\n'), B)).toBe('none|');
    expect(ask(join(root, 'no-such-queue-file'), B)).toBe('none|');
    expect(run(`bake_newer_release_waiting "" 1 && echo waiting || echo none`).out).toBe('none');
  });

  it('stops counting a waiter once it has gone, though its verdict is cached', () => {
    const gone = spawn('/bin/bash', ['-c', 'exec -a deploy.sh sleep 60'], { stdio: 'ignore' });
    children.push(gone);
    const file = queue(`${gone.pid}\n${C}\npush\n${T}\n`);
    const out = run(
      `bake_newer_release_waiting ${file} 1 ${B} ${clone} && echo waiting || echo none\n` +
        `kill ${gone.pid}; wait ${gone.pid} 2>/dev/null; sleep 0.2\n` +
        `bake_newer_release_waiting ${file} 1 ${B} ${clone} && echo waiting || echo none`,
    ).out;
    expect(out).toBe('waiting\nnone');
  });
});

/**
 * The shipped defaults, sized for the 2-minute bake: hotswap-web.sh probes every 20 s for 120 s, so rounds land at about
 * 20, 40, ... 120 s. A 30 s grace leaves five counted rounds, enough for the policy to act on a broken or unreachable
 * release before the bake ends.
 */
describe.skipIf(process.platform === 'win32')('bake policy: the 2-minute defaults', () => {
  const bake = (rc: (t: number) => number) => {
    const rounds: Array<[number, number]> = [20, 40, 60, 80, 100, 120].map((t) => [rc(t), t]);
    return run(
      `for r in ${rounds.map(([c, t]) => `"${c}:${t}"`).join(' ')}; do\n` +
        `  bake_policy_probe "\${r%%:*}" "\${r##*:}" || { echo "ROLLBACK at \${r##*:}: $BAKE_REASON"; exit 0; }\n` +
        `done; echo ok`,
    ).out;
  };

  it('bakes for 120 s, with a 30 s grace, 3 broken or 4 failed rounds, and a 70 s preempt minimum', () => {
    expect(readFileSync(resolve('deploy/hotswap-web.sh'), 'utf8')).toContain('BAKE_SECONDS="${BAKE_SECONDS:-120}"');
    expect(run('echo "$BAKE_GRACE_SECONDS $BAKE_FAIL_THRESHOLD $BAKE_SOFT_FAIL_THRESHOLD $BAKE_PREEMPT_MIN_SECONDS"').out).toBe(
      '30 3 4 70',
    );
  });

  it('rolls back a release that answers broken from the first counted round, by 80 s', () => {
    expect(bake(() => 1)).toBe('ROLLBACK at 80: 3 consecutive broken responses during the bake');
  });

  it('rolls back a release that stops answering, by 100 s', () => {
    expect(bake((t) => (t < 40 ? 0 : 2))).toBe('ROLLBACK at 100: 4 consecutive failed rounds (slow or unreachable) during the bake');
  });

  it('catches a crash loop slower than the bake: one restart every 90 s rolls back at the next round past 140 s', () => {
    // Rounds every 20 s until the bake's end, which a tolerated restart moves out to 300 s after the round that saw it.
    // Crashes at 45 s, 135 s, 225 s ...: the 120 s bake alone would see only the first.
    const out = run(
      `end=120; t=0\n` +
        `while [ "$t" -lt "$end" ]; do t=$((t + 20)); n=$(( t < 45 ? 0 : (t - 45) / 90 + 1 ))\n` +
        `  bake_policy_container true "$n" 0 || { echo "ROLLBACK at $t: $BAKE_REASON"; exit 0; }\n` +
        `  bake_policy_restart_watch "$end" "$t" && end=$BAKE_WATCH_END\n` +
        `done; echo "ok at $t"`,
    ).out;
    expect(out).toBe('ROLLBACK at 140: the new container restarted 2x during the bake (restarts 0→2, 1 tolerated)');
  });

  it('keeps a release that fails only inside the grace, or has a slow spell that ends', () => {
    expect(bake((t) => (t <= 20 ? 1 : 0))).toBe('ok');
    expect(bake((t) => (t >= 40 && t <= 80 ? 2 : 0))).toBe('ok');
  });
});
