/**
 * Waits, inside a workflow run, for an artifact another job of the same run uploads, without `needs:` on that job.
 * (candidate-image.yml: `build` waits for `seed`'s image-variant seed, `test` for `build`'s candidate digests. Both
 * jobs run it, `build` with a write token, so it imports node builtins only.)
 *
 *   node scripts/ci/await-run-artifact.mjs --job <job> --artifact <name> --timeout <seconds> [--poll <seconds>]
 *                                          [--fast-poll <seconds> --fast-after <seconds> [--fast-until <seconds>]]
 *                                          [--job-timeout <seconds>] [--fresh]
 *
 * It polls the run's artifacts and jobs (GET /actions/runs/{id}/artifacts and /jobs, which need `actions: read`)
 * until one of three things:
 *  - the artifact is there: found=true and its id (for actions/download-artifact's `artifact-ids`). With --fresh only
 *    an artifact created after the job's latest attempt started counts: a re-run must not pick up the artifact an
 *    earlier attempt left behind, and an attempt that re-runs only the failed jobs keeps the earlier, still current one;
 *  - the job finished without uploading it (it failed, was cancelled or skipped, or had nothing to hand over):
 *    found=false, finished=true, with the job's conclusion, and expired=true when the artifact was there but has
 *    expired (a re-run of only the waiting job after the artifact's retention);
 *  - the timeout ran out, or the job never showed up: found=false, finished=false.
 * The timeout counts from the script's start. With --job-timeout (the job's own timeout-minutes, in seconds) the wait
 * also lasts while the job is still running and could still succeed: until JOB_TIMEOUT_GRACE_SECONDS after the job's
 * own limit, counted from when the job started, so a slow build that succeeds is never given up on first.
 * A request that fails is retried until the timeout; one the API refuses for the rate limit waits for the limit's
 * reset (x-ratelimit-reset, or retry-after) instead of spending more of it. The script never fails the step. It
 * writes found, id, finished, conclusion, expired and reason to GITHUB_OUTPUT.
 */
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * One round's verdict from what the API answered.
 * @param {{ job?: { status?: string, conclusion?: string | null, started_at?: string | null } | null,
 *           artifacts: Array<{ id?: number, name?: string, expired?: boolean, created_at?: string }>,
 *           name: string, fresh: boolean }} round
 * @returns {{ state: 'found', id: number }
 *   | { state: 'finished', conclusion: string, expired: boolean, reason: string }
 *   | { state: 'wait', reason: string }}
 */
export function judgeRound({ job, artifacts, name, fresh }) {
  const since = fresh ? Date.parse(job?.started_at ?? '') : -Infinity;
  const current = artifacts
    .filter((artifact) => artifact.name === name && Number.isInteger(artifact.id))
    .filter((artifact) => !fresh || (Number.isFinite(since) && Date.parse(artifact.created_at ?? '') >= since));
  const usable = current
    .filter((artifact) => !artifact.expired)
    .sort((a, b) => Date.parse(b.created_at ?? '') - Date.parse(a.created_at ?? ''));
  if (usable.length) return { state: 'found', id: usable[0].id };
  if (!job) return { state: 'wait', reason: 'the job has not started' };
  if (job.status === 'completed') {
    const conclusion = job.conclusion || 'unknown';
    const expired = current.length > 0;
    const what = expired ? `uploaded ${name}, which has expired` : `ended without uploading ${name}`;
    return { state: 'finished', conclusion, expired, reason: `the job (${conclusion}) ${what}` };
  }
  return { state: 'wait', reason: `the job is ${job.status ?? 'in an unknown state'}` };
}

/**
 * When the wait ends: the timeout from the start, or, with a job timeout and the job running, the job's own limit
 * plus a grace, whichever is later. Times in ms.
 */
export function waitDeadline({ start, timeout, jobTimeout, job }) {
  const own = start + timeout * 1000;
  if (!jobTimeout || job?.status !== 'in_progress') return own;
  const jobStart = Date.parse(job.started_at ?? '');
  if (!Number.isFinite(jobStart)) return own;
  return Math.max(own, jobStart + (jobTimeout + JOB_TIMEOUT_GRACE_SECONDS) * 1000);
}

/**
 * How long a refused request asks to wait, in ms from `nowMs`, or null when the refusal is not the rate limit.
 * GitHub answers 403 or 429 with x-ratelimit-remaining 0 and x-ratelimit-reset (epoch seconds) for the primary limit,
 * and retry-after (seconds) for a secondary one.
 * @param {{ status: number, headers: { get(name: string): string | null } }} response
 */
export function rateLimitWait(response, nowMs) {
  if (response.status !== 403 && response.status !== 429) return null;
  const seconds = (name) => {
    const value = response.headers.get(name);
    return value !== null && /^\d+$/.test(value.trim()) ? Number(value) : null;
  };
  const retryAfter = seconds('retry-after');
  if (retryAfter !== null) return retryAfter * 1000;
  if (response.headers.get('x-ratelimit-remaining') !== '0') return null;
  const reset = seconds('x-ratelimit-reset');
  return reset !== null ? Math.max(0, reset * 1000 - nowMs) : SLOW_POLL_SECONDS * 1000;
}

/** `--flag value` pairs and bare `--flag`s. */
export function parseArgs(argv) {
  const args = { fresh: false };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === '--fresh') args.fresh = true;
    else if (['--job', '--artifact', '--timeout', '--poll', '--job-timeout', '--fast-poll', '--fast-after', '--fast-until'].includes(flag))
      args[flag.slice(2)] = argv[++i];
    else throw new Error(`unknown argument ${flag}`);
  }
  if (!args.job || !args.artifact) throw new Error('--job and --artifact are required');
  const timeout = Number(args.timeout ?? 60);
  if (!Number.isFinite(timeout) || timeout < 0) throw new Error(`bad --timeout ${args.timeout}`);
  const poll = Number(args.poll ?? POLL_SECONDS);
  if (!Number.isFinite(poll) || poll < 1 || poll > SLOW_POLL_SECONDS) throw new Error(`bad --poll ${args.poll}`);
  const jobTimeout = Number(args['job-timeout'] ?? 0);
  if (!Number.isFinite(jobTimeout) || jobTimeout < 0) throw new Error(`bad --job-timeout ${args['job-timeout']}`);
  const fast = parseFastWindow(args);
  return { job: args.job, artifact: args.artifact, timeout, poll, jobTimeout, fresh: args.fresh, ...fast };
}

/**
 * The optional fast window: from --fast-after to --fast-until seconds into the wait (the slow switch at
 * SLOW_AFTER_SECONDS by default), rounds come every --fast-poll seconds instead of every --poll. For a wait whose
 * artifact usually lands at a known time (`test`'s wait for build's digests, about three minutes in), so the upload is
 * seen within seconds without paying for fast rounds over the whole wait. --fast-poll and --fast-after go together.
 */
function parseFastWindow(args) {
  const given = ['fast-poll', 'fast-after', 'fast-until'].filter((name) => args[name] !== undefined);
  if (!given.length) return {};
  if (args['fast-poll'] === undefined || args['fast-after'] === undefined) throw new Error('--fast-poll and --fast-after go together');
  const fastPoll = Number(args['fast-poll']);
  if (!Number.isFinite(fastPoll) || fastPoll < 1 || fastPoll > SLOW_POLL_SECONDS) throw new Error(`bad --fast-poll ${args['fast-poll']}`);
  const fastAfter = Number(args['fast-after']);
  if (!Number.isFinite(fastAfter) || fastAfter < 0) throw new Error(`bad --fast-after ${args['fast-after']}`);
  const fastUntil = Number(args['fast-until'] ?? SLOW_AFTER_SECONDS);
  if (!Number.isFinite(fastUntil) || fastUntil <= fastAfter || fastUntil > SLOW_AFTER_SECONDS)
    throw new Error(`bad --fast-until ${args['fast-until']}`);
  return { fastPoll, fastAfter, fastUntil };
}

/**
 * The pause before the next round, in seconds, `waited` seconds into the wait (before a rate-limit wait or a
 * finished job's grace): the fast window's pace inside it, `poll` before SLOW_AFTER_SECONDS, SLOW_POLL_SECONDS after.
 * A pause never runs past the window's start, so the first fast round comes at --fast-after, not up to a poll later.
 * @param {{ poll?: number, fastPoll?: number, fastAfter?: number, fastUntil?: number }} args
 */
export function pollPause(args, waited) {
  const poll = args.poll ?? POLL_SECONDS;
  if (waited >= SLOW_AFTER_SECONDS) return SLOW_POLL_SECONDS;
  if (args.fastPoll === undefined || args.fastAfter === undefined) return poll;
  const until = args.fastUntil ?? SLOW_AFTER_SECONDS;
  if (waited >= args.fastAfter && waited < until) return Math.min(args.fastPoll, until - waited);
  if (waited < args.fastAfter) return Math.min(poll, args.fastAfter - waited);
  return poll;
}

/**
 * Polls until the artifact is there, the job ended without it, or the deadline (waitDeadline). Every `poll` seconds
 * (POLL_SECONDS unless given) for the first ten minutes, then every SLOW_POLL_SECONDS; every `fastPoll` seconds inside
 * the fast window when one is given (pollPause). The repository's GITHUB_TOKENs
 * share 1,000 API requests an hour with every other run (promotion's waits, the status posts), so a round reads the
 * artifacts, and the jobs only every JOBS_EVERY-th round while the job is known to be running: a 45-minute wait at
 * 30 s costs about 80 requests. The jobs are read every round while the job is not seen running, and again before a
 * "finished" can end the wait, so "finished" always comes from a job read before the artifact list.
 * A job that finished is read once more after FINISH_GRACE_SECONDS, so an upload the artifact list did not show yet
 * still counts.
 * @param {{ job: string, artifact: string, timeout: number, poll?: number, jobTimeout?: number, fresh: boolean,
 *           fastPoll?: number, fastAfter?: number, fastUntil?: number }} args
 * @param {Record<string, string | undefined>} env
 * @param {{ fetch?: typeof fetch, now?: () => number, sleep?: (ms: number) => Promise<void>, log?: (line: string) => void }} [io]
 */
export async function awaitArtifact(args, env, io = {}) {
  const fetchImpl = io.fetch ?? fetch;
  const now = io.now ?? Date.now;
  const sleep = io.sleep ?? ((ms) => new Promise((done) => setTimeout(done, ms)));
  const log = io.log ?? ((line) => process.stdout.write(`${line}\n`));
  const api = env.GITHUB_API_URL || 'https://api.github.com';
  const runPath = `${api}/repos/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID}`;
  const get = async (url) => {
    const response = await fetchImpl(url, {
      headers: { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: 'application/vnd.github+json', 'X-GitHub-Api-Version': '2022-11-28' },
      signal: AbortSignal.timeout(20_000),
    });
    if (!response.ok) {
      const error = new Error(`${url}: HTTP ${response.status}`);
      error.retryIn = rateLimitWait(response, now());
      throw error;
    }
    return response.json();
  };
  const start = now();
  let deadline = start + args.timeout * 1000;
  let finishedOnce = false;
  /** The job as last read: reused, while it is running, in the rounds that read only the artifacts. */
  let job = null;
  for (let round = 0; ; round++) {
    let verdict = null;
    let retryIn = null;
    try {
      // The job first: an artifact uploaded before the job was seen finished is in the list read after it.
      if (job?.status !== 'in_progress' || finishedOnce || round % JOBS_EVERY === 0) {
        const { jobs = [] } = await get(`${runPath}/jobs?filter=latest&per_page=100`);
        job = jobs.find((candidate) => candidate.name === args.job) ?? null;
      }
      const { artifacts = [] } = await get(`${runPath}/artifacts?name=${encodeURIComponent(args.artifact)}&per_page=100`);
      verdict = judgeRound({ job, artifacts, name: args.artifact, fresh: args.fresh });
    } catch (error) {
      retryIn = error?.retryIn ?? null;
      const message = error instanceof Error ? error.message : error;
      if (retryIn !== null) log(`The API's rate limit is spent (${message}); waiting ${Math.ceil(retryIn / 1000)} s for it to reset`);
      else log(`A request failed (${message}); retrying`);
    }
    if (verdict?.state === 'found') return { found: true, id: verdict.id, finished: false, reason: `${args.artifact} is artifact ${verdict.id}` };
    if (verdict?.state === 'finished') {
      if (finishedOnce)
        return { found: false, finished: true, conclusion: verdict.conclusion, expired: verdict.expired, reason: verdict.reason };
      finishedOnce = true;
    }
    deadline = waitDeadline({ start, timeout: args.timeout, jobTimeout: args.jobTimeout, job });
    if (now() >= deadline) {
      const waited = Math.round((now() - start) / 1000);
      return { found: false, finished: false, reason: `no ${args.artifact} after ${waited} s (${verdict?.reason ?? 'the requests failed'})` };
    }
    const waited = (now() - start) / 1000;
    let pause = (finishedOnce ? FINISH_GRACE_SECONDS : pollPause(args, waited)) * 1000;
    if (retryIn !== null) pause = Math.max(pause, retryIn + 1000);
    if (!finishedOnce && retryIn === null) log(`Waiting for ${args.artifact} from ${args.job}: ${verdict?.reason ?? 'no answer yet'}`);
    await sleep(Math.min(pause, Math.max(0, deadline - now())));
  }
}

export const POLL_SECONDS = 5;
export const SLOW_POLL_SECONDS = 60;
/** How far into the wait rounds slow to SLOW_POLL_SECONDS. */
export const SLOW_AFTER_SECONDS = 600;
export const FINISH_GRACE_SECONDS = 5;
/** While the job is running, its status is read every this many rounds (the artifacts every round). */
export const JOBS_EVERY = 3;
/** With --job-timeout: how long past the job's own limit the wait lasts (the job's end and its last upload). */
export const JOB_TIMEOUT_GRACE_SECONDS = 120;

/** The step outputs. */
export function outputLines(result) {
  return [
    `found=${result.found}`,
    `id=${result.found ? result.id : ''}`,
    `finished=${result.finished}`,
    `conclusion=${result.finished ? (result.conclusion ?? '') : ''}`,
    `expired=${result.expired === true}`,
    `reason=${result.reason.replace(/[\r\n]+/g, ' ')}`,
  ];
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  let result;
  try {
    result = await awaitArtifact(parseArgs(process.argv.slice(2)), process.env);
  } catch (error) {
    result = { found: false, finished: false, reason: `could not wait (${error instanceof Error ? error.message : error})` };
  }
  process.stdout.write(`${result.reason}\n`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `${outputLines(result).join('\n')}\n`);
}
