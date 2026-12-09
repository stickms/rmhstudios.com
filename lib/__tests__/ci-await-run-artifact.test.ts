/**
 * The wait candidate-image.yml uses instead of `needs:` (scripts/ci/await-run-artifact.mjs): `build` waits at most a
 * minute for `seed`'s image-variant seed, `test` for `build`'s candidate digests. A wrong "found" would test or seed
 * from the wrong artifact, and a wrong "finished" would end the tests early, so each verdict is pinned here, with the
 * polling budget (the repository's tokens share 1,000 API requests an hour).
 */
import { describe, expect, it } from 'vitest';
import {
  awaitArtifact,
  FINISH_GRACE_SECONDS,
  judgeRound,
  outputLines,
  parseArgs,
  POLL_SECONDS,
  SLOW_POLL_SECONDS,
} from '../../scripts/ci/await-run-artifact.mjs';

const started = '2026-12-09T10:00:00Z';
const artifact = (id: number, created_at: string, overrides: Record<string, unknown> = {}) => ({ id, name: 'candidate-digests', created_at, expired: false, ...overrides });

describe('one round', () => {
  const running = { status: 'in_progress', conclusion: null, started_at: started };
  it('finds the artifact, the newest when a re-run left two', () => {
    expect(judgeRound({ job: running, artifacts: [artifact(1, '2026-12-09T10:05:00Z'), artifact(2, '2026-12-09T10:09:00Z')], name: 'candidate-digests', fresh: false })).toEqual({
      state: 'found',
      id: 2,
    });
  });

  it('with --fresh, ignores an artifact older than the job’s latest attempt', () => {
    const old = [artifact(1, '2026-12-09T09:00:00Z')];
    expect(judgeRound({ job: running, artifacts: old, name: 'candidate-digests', fresh: true }).state).toBe('wait');
    expect(judgeRound({ job: { ...running, started_at: null }, artifacts: old, name: 'candidate-digests', fresh: true }).state).toBe('wait');
    expect(judgeRound({ job: running, artifacts: [artifact(3, '2026-12-09T10:01:00Z')], name: 'candidate-digests', fresh: true })).toEqual({ state: 'found', id: 3 });
  });

  it('ignores expired artifacts, other names and entries without an id', () => {
    const artifacts = [
      artifact(1, '2026-12-09T10:05:00Z', { expired: true }),
      artifact(2, '2026-12-09T10:05:00Z', { name: 'other' }),
      artifact(Number.NaN, '2026-12-09T10:05:00Z'),
    ];
    expect(judgeRound({ job: running, artifacts, name: 'candidate-digests', fresh: false }).state).toBe('wait');
  });

  it('calls a completed job without the artifact finished, whatever its conclusion', () => {
    for (const conclusion of ['success', 'failure', 'cancelled', 'skipped'])
      expect(judgeRound({ job: { status: 'completed', conclusion, started_at: started }, artifacts: [], name: 'x', fresh: true }).state).toBe('finished');
  });

  it('waits for a job not listed yet or still queued', () => {
    expect(judgeRound({ job: null, artifacts: [], name: 'x', fresh: false }).state).toBe('wait');
    expect(judgeRound({ job: { status: 'queued' }, artifacts: [], name: 'x', fresh: false }).state).toBe('wait');
  });
});

describe('the arguments', () => {
  it('reads the flags', () => {
    expect(parseArgs(['--job', 'build', '--artifact', 'candidate-digests', '--timeout', '2700', '--poll', '15', '--fresh'])).toEqual({
      job: 'build',
      artifact: 'candidate-digests',
      timeout: 2700,
      poll: 15,
      fresh: true,
    });
    expect(parseArgs(['--job', 'seed', '--artifact', 'variants-seed'])).toEqual({ job: 'seed', artifact: 'variants-seed', timeout: 60, poll: POLL_SECONDS, fresh: false });
  });

  it.each([[['--artifact', 'a']], [['--job', 'j', '--artifact', 'a', '--timeout', '-1']], [['--job', 'j', '--artifact', 'a', '--poll', '0']], [['--job', 'j', '--artifact', 'a', '--bogus']]])(
    'refuses %j',
    (argv) => {
      expect(() => parseArgs(argv)).toThrow();
    },
  );
});

/** A run whose API answers `rounds[i]` on the i-th round (the last one forever), on a fake clock. */
function fakeRun(rounds: Array<{ job?: object | null; artifacts?: object[]; fail?: boolean }>) {
  let clock = 0;
  let round = 0;
  const sleeps: number[] = [];
  const urls: string[] = [];
  const fetch = async (url: string) => {
    urls.push(url);
    const answer = rounds[Math.min(round, rounds.length - 1)]!;
    if (url.includes('/artifacts')) round++;
    if (answer.fail) return new Response('no', { status: 502 });
    return Response.json(url.includes('/jobs') ? { jobs: answer.job ? [{ name: 'build', ...answer.job }] : [] } : { artifacts: answer.artifacts ?? [] });
  };
  return {
    sleeps,
    urls,
    io: {
      fetch: fetch as unknown as typeof globalThis.fetch,
      now: () => clock,
      sleep: async (ms: number) => {
        sleeps.push(ms / 1000);
        clock += ms;
      },
      log: () => {},
    },
  };
}
const env = { GITHUB_REPOSITORY: 'o/r', GITHUB_RUN_ID: '42', GH_TOKEN: 't' };
const args = { job: 'build', artifact: 'candidate-digests', timeout: 2700, poll: 15, fresh: true };
const running = { status: 'in_progress', started_at: '1970-01-01T00:00:00Z' };

describe('waiting', () => {
  it('returns the artifact once it appears, reading this run’s jobs and artifacts', async () => {
    const run = fakeRun([{ job: running }, { job: running }, { job: running, artifacts: [artifact(7, '1970-01-01T00:20:00Z')] }]);
    const result = await awaitArtifact(args, env, run.io);
    expect(result).toEqual({ found: true, id: 7, finished: false, reason: 'candidate-digests is artifact 7' });
    expect(run.sleeps).toEqual([15, 15]);
    expect(run.urls[0]).toBe('https://api.github.com/repos/o/r/actions/runs/42/jobs?filter=latest&per_page=100');
    expect(run.urls[1]).toBe('https://api.github.com/repos/o/r/actions/runs/42/artifacts?name=candidate-digests&per_page=100');
  });

  it('reads once more after the job is seen finished, then answers finished', async () => {
    const done = { status: 'completed', conclusion: 'failure', started_at: '1970-01-01T00:00:00Z' };
    const run = fakeRun([{ job: done }]);
    expect(await awaitArtifact(args, env, run.io)).toMatchObject({ found: false, finished: true });
    expect(run.sleeps).toEqual([FINISH_GRACE_SECONDS]);
  });

  it('takes an upload the grace read shows', async () => {
    const done = { status: 'completed', conclusion: 'success', started_at: '1970-01-01T00:00:00Z' };
    const run = fakeRun([{ job: done }, { job: done, artifacts: [artifact(9, '1970-01-01T00:00:01Z')] }]);
    expect(await awaitArtifact(args, env, run.io)).toMatchObject({ found: true, id: 9 });
  });

  it('keeps polling through failed requests, slower after ten minutes, and stops at the timeout', async () => {
    const run = fakeRun([{ fail: true }, { job: running }]);
    const result = await awaitArtifact({ ...args, timeout: 900 }, env, run.io);
    expect(result).toMatchObject({ found: false, finished: false });
    expect(result.reason).toContain('no candidate-digests after 900 s');
    expect(run.sleeps.slice(0, 40).every((s) => s === 15)).toBe(true);
    expect(run.sleeps.filter((s) => s === SLOW_POLL_SECONDS).length).toBe(10);
    expect(run.sleeps.reduce((a, b) => a + b, 0)).toBe(900);
    // Two requests a round: a 45-minute wait stays near 220 of the hour's 1,000.
    expect(run.urls.length).toBeLessThanOrEqual(2 * (600 / 15 + 300 / SLOW_POLL_SECONDS + 1));
  });

  it('answers at once with a timeout of 0', async () => {
    const run = fakeRun([{ job: running }]);
    expect(await awaitArtifact({ ...args, timeout: 0 }, env, run.io)).toMatchObject({ found: false, finished: false });
    expect(run.sleeps).toEqual([]);
  });

  it('writes one output line per value', () => {
    expect(outputLines({ found: true, id: 7, finished: false, reason: 'a\nb' })).toEqual(['found=true', 'id=7', 'finished=false', 'reason=a b']);
    expect(outputLines({ found: false, finished: true, reason: 'r' })).toEqual(['found=false', 'id=', 'finished=true', 'reason=r']);
  });
});
