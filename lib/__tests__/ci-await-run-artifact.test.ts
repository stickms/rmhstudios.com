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
  JOB_TIMEOUT_GRACE_SECONDS,
  JOBS_EVERY,
  judgeRound,
  outputLines,
  parseArgs,
  POLL_SECONDS,
  rateLimitWait,
  SLOW_POLL_SECONDS,
  waitDeadline,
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

  it('calls a completed job without the artifact finished, whatever its conclusion, and names the conclusion', () => {
    for (const conclusion of ['success', 'failure', 'cancelled', 'skipped'])
      expect(judgeRound({ job: { status: 'completed', conclusion, started_at: started }, artifacts: [], name: 'x', fresh: true })).toMatchObject({
        state: 'finished',
        conclusion,
        expired: false,
      });
    expect(judgeRound({ job: { status: 'completed', conclusion: null, started_at: started }, artifacts: [], name: 'x', fresh: true })).toMatchObject({
      conclusion: 'unknown',
    });
  });

  /** A re-run of only the waiting job, after the artifact's retention: the job succeeded, but its upload is gone. */
  it('says when the finished job’s artifact has expired, but not for an expired one from an earlier attempt', () => {
    const done = { status: 'completed', conclusion: 'success', started_at: started };
    const gone = [artifact(1, '2026-12-09T10:05:00Z', { expired: true })];
    expect(judgeRound({ job: done, artifacts: gone, name: 'candidate-digests', fresh: true })).toMatchObject({ state: 'finished', expired: true });
    const older = [artifact(1, '2026-12-09T09:05:00Z', { expired: true })];
    expect(judgeRound({ job: done, artifacts: older, name: 'candidate-digests', fresh: true })).toMatchObject({ state: 'finished', expired: false });
  });

  it('waits for a job not listed yet or still queued', () => {
    expect(judgeRound({ job: null, artifacts: [], name: 'x', fresh: false }).state).toBe('wait');
    expect(judgeRound({ job: { status: 'queued' }, artifacts: [], name: 'x', fresh: false }).state).toBe('wait');
  });
});

describe('the arguments', () => {
  it('reads the flags', () => {
    expect(parseArgs(['--job', 'build', '--artifact', 'candidate-digests', '--timeout', '2700', '--poll', '30', '--job-timeout', '3000', '--fresh'])).toEqual({
      job: 'build',
      artifact: 'candidate-digests',
      timeout: 2700,
      poll: 30,
      jobTimeout: 3000,
      fresh: true,
    });
    expect(parseArgs(['--job', 'seed', '--artifact', 'variants-seed'])).toEqual({
      job: 'seed',
      artifact: 'variants-seed',
      timeout: 60,
      poll: POLL_SECONDS,
      jobTimeout: 0,
      fresh: false,
    });
  });

  it.each([
    [['--artifact', 'a']],
    [['--job', 'j', '--artifact', 'a', '--timeout', '-1']],
    [['--job', 'j', '--artifact', 'a', '--poll', '0']],
    [['--job', 'j', '--artifact', 'a', '--poll', String(SLOW_POLL_SECONDS + 1)]],
    [['--job', 'j', '--artifact', 'a', '--job-timeout', 'soon']],
    [['--job', 'j', '--artifact', 'a', '--bogus']],
  ])(
    'refuses %j',
    (argv) => {
      expect(() => parseArgs(argv)).toThrow();
    },
  );
});

/** A run whose API answers `rounds[i]` on the i-th round (the last one forever), on a fake clock. */
function fakeRun(rounds: Array<{ job?: object | null; artifacts?: object[]; fail?: boolean; limited?: Record<string, string> }>) {
  let clock = 0;
  let round = 0;
  const sleeps: number[] = [];
  const urls: string[] = [];
  const fetch = async (url: string) => {
    urls.push(url);
    const answer = rounds[Math.min(round, rounds.length - 1)]!;
    if (url.includes('/artifacts')) round++;
    if (answer.fail) return new Response('no', { status: 502 });
    if (answer.limited) {
      round++;
      return new Response('rate limited', { status: 403, headers: answer.limited });
    }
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
    expect(await awaitArtifact(args, env, run.io)).toMatchObject({ found: false, finished: true, conclusion: 'failure', expired: false });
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
    expect(run.sleeps.filter((s) => s === SLOW_POLL_SECONDS).length).toBe(300 / SLOW_POLL_SECONDS);
    expect(run.sleeps.reduce((a, b) => a + b, 0)).toBe(900);
  });

  /** The repository's GITHUB_TOKENs share 1,000 API requests an hour, with every other pull request's waits. */
  it('reads the jobs only every few rounds while the job runs, so a 45-minute wait at 30 s costs under 90 requests', async () => {
    const run = fakeRun([{ job: running }]);
    await awaitArtifact({ ...args, poll: 30 }, env, run.io);
    const rounds = run.urls.filter((url) => url.includes('/artifacts')).length;
    const jobReads = run.urls.filter((url) => url.includes('/jobs')).length;
    expect(rounds).toBe(600 / 30 + (2700 - 600) / SLOW_POLL_SECONDS + 1);
    expect(jobReads).toBe(Math.ceil(rounds / JOBS_EVERY));
    expect(run.urls.length).toBeLessThan(90);
  });

  it('reads the jobs every round until the job is seen running, and finishes only on a fresh job read', async () => {
    const done = { status: 'completed', conclusion: 'success', started_at: '1970-01-01T00:00:00Z' };
    const run = fakeRun([{ job: null }, { job: { status: 'queued' } }, { job: running }, { job: running }, { job: running }, { job: running }, { job: done }]);
    const result = await awaitArtifact(args, env, run.io);
    expect(result).toMatchObject({ found: false, finished: true, conclusion: 'success' });
    const kinds = run.urls.map((url) => (url.includes('/jobs') ? 'j' : 'a')).join('');
    // Rounds 0-2 read the jobs (not started, queued, running), round 3 is a JOBS_EVERY round; rounds 4 and 5 reuse
    // "running", which never ends the wait; round 6 reads the jobs and sees it done, and the grace round reads again.
    expect(JOBS_EVERY).toBe(3);
    expect(kinds).toBe('ja'.repeat(4) + 'a' + 'a' + 'ja' + 'ja');
  });

  it('with --job-timeout, keeps waiting while the job runs until its own limit has passed', async () => {
    const run = fakeRun([{ job: running }]);
    const result = await awaitArtifact({ ...args, poll: 30, timeout: 600, jobTimeout: 3000 }, env, run.io);
    expect(result).toMatchObject({ found: false, finished: false });
    // The job started at 0 on the fake clock: its limit plus the grace, not the 600 s timeout.
    expect(run.sleeps.reduce((a, b) => a + b, 0)).toBe(3000 + JOB_TIMEOUT_GRACE_SECONDS);
    expect(result.reason).toContain(`after ${3000 + JOB_TIMEOUT_GRACE_SECONDS} s`);
  });

  it('with --job-timeout, does not extend the wait for a job that is not running', async () => {
    const run = fakeRun([{ job: { status: 'queued' } }]);
    await awaitArtifact({ ...args, poll: 30, timeout: 600, jobTimeout: 3000 }, env, run.io);
    expect(run.sleeps.reduce((a, b) => a + b, 0)).toBe(600);
  });

  it('waits for the rate limit’s reset instead of spending more of it', async () => {
    const run = fakeRun([
      { limited: { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': '600' } },
      { job: running, artifacts: [artifact(5, '1970-01-01T00:11:00Z')] },
    ]);
    const result = await awaitArtifact(args, env, run.io);
    expect(result).toMatchObject({ found: true, id: 5 });
    // The reset is 600 s after the fake clock's start; one second's margin.
    expect(run.sleeps).toEqual([601]);
  });

  it('answers at once with a timeout of 0', async () => {
    const run = fakeRun([{ job: running }]);
    expect(await awaitArtifact({ ...args, timeout: 0 }, env, run.io)).toMatchObject({ found: false, finished: false });
    expect(run.sleeps).toEqual([]);
  });

  it('writes one output line per value', () => {
    expect(outputLines({ found: true, id: 7, finished: false, reason: 'a\nb' })).toEqual([
      'found=true',
      'id=7',
      'finished=false',
      'conclusion=',
      'expired=false',
      'reason=a b',
    ]);
    expect(outputLines({ found: false, finished: true, conclusion: 'failure', expired: false, reason: 'r' })).toEqual([
      'found=false',
      'id=',
      'finished=true',
      'conclusion=failure',
      'expired=false',
      'reason=r',
    ]);
    expect(outputLines({ found: false, finished: true, conclusion: 'success', expired: true, reason: 'r' })).toContain('expired=true');
  });
});

describe('the deadline and the rate limit', () => {
  it('extends the wait only for a running job with a known start, to its own limit plus the grace', () => {
    const job = { status: 'in_progress', started_at: '1970-01-01T00:10:00Z' };
    expect(waitDeadline({ start: 0, timeout: 2700, jobTimeout: 3000, job })).toBe((600 + 3000 + JOB_TIMEOUT_GRACE_SECONDS) * 1000);
    expect(waitDeadline({ start: 0, timeout: 2700, jobTimeout: 0, job })).toBe(2700_000);
    expect(waitDeadline({ start: 0, timeout: 2700, jobTimeout: 3000, job: { ...job, started_at: null } })).toBe(2700_000);
    expect(waitDeadline({ start: 0, timeout: 2700, jobTimeout: 3000, job: { status: 'queued' } })).toBe(2700_000);
    expect(waitDeadline({ start: 0, timeout: 2700, jobTimeout: 3000, job: null })).toBe(2700_000);
    // Never shorter than the timeout itself.
    expect(waitDeadline({ start: 0, timeout: 9000, jobTimeout: 60, job })).toBe(9000_000);
  });

  it('reads the reset from a rate-limit refusal, and nothing from any other failure', () => {
    const answer = (status: number, headers: Record<string, string>) => new Response('', { status, headers });
    expect(rateLimitWait(answer(403, { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': '100' }), 40_000)).toBe(60_000);
    expect(rateLimitWait(answer(429, { 'retry-after': '20' }), 0)).toBe(20_000);
    expect(rateLimitWait(answer(403, { 'retry-after': '5', 'x-ratelimit-remaining': '12' }), 0)).toBe(5_000);
    expect(rateLimitWait(answer(403, { 'x-ratelimit-remaining': '0', 'x-ratelimit-reset': '10' }), 40_000)).toBe(0);
    expect(rateLimitWait(answer(403, { 'x-ratelimit-remaining': '0' }), 0)).toBe(SLOW_POLL_SECONDS * 1000);
    // A permission refusal is not the rate limit: it is retried at the poll's pace.
    expect(rateLimitWait(answer(403, { 'x-ratelimit-remaining': '900' }), 0)).toBeNull();
    expect(rateLimitWait(answer(502, {}), 0)).toBeNull();
  });
});
