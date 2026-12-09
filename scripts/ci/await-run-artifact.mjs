/**
 * Waits, inside a workflow run, for an artifact another job of the same run uploads, without `needs:` on that job.
 * (candidate-image.yml: `build` waits for `seed`'s image-variant seed, `test` for `build`'s candidate digests. Both
 * jobs run it, `build` with a write token, so it imports node builtins only.)
 *
 *   node scripts/ci/await-run-artifact.mjs --job <job> --artifact <name> --timeout <seconds> [--poll <seconds>] [--fresh]
 *
 * It polls the run's artifacts and jobs (GET /actions/runs/{id}/artifacts and /jobs, which need `actions: read`)
 * until one of three things:
 *  - the artifact is there: found=true and its id (for actions/download-artifact's `artifact-ids`). With --fresh only
 *    an artifact created after the job's latest attempt started counts: a re-run must not pick up the artifact an
 *    earlier attempt left behind, and an attempt that re-runs only the failed jobs keeps the earlier, still current one;
 *  - the job finished without uploading it (it failed, was cancelled or skipped, or had nothing to hand over):
 *    found=false, finished=true;
 *  - the timeout ran out, or the job never showed up: found=false, finished=false.
 * A request that fails is retried until the timeout; the script never fails the step. It writes found, id, finished
 * and reason to GITHUB_OUTPUT.
 */
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * One round's verdict from what the API answered.
 * @param {{ job?: { status?: string, conclusion?: string | null, started_at?: string | null } | null,
 *           artifacts: Array<{ id?: number, name?: string, expired?: boolean, created_at?: string }>,
 *           name: string, fresh: boolean }} round
 * @returns {{ state: 'found', id: number } | { state: 'finished', reason: string } | { state: 'wait', reason: string }}
 */
export function judgeRound({ job, artifacts, name, fresh }) {
  const since = fresh ? Date.parse(job?.started_at ?? '') : -Infinity;
  const usable = artifacts
    .filter((artifact) => artifact.name === name && !artifact.expired && Number.isInteger(artifact.id))
    .filter((artifact) => !fresh || (Number.isFinite(since) && Date.parse(artifact.created_at ?? '') >= since))
    .sort((a, b) => Date.parse(b.created_at ?? '') - Date.parse(a.created_at ?? ''));
  if (usable.length) return { state: 'found', id: usable[0].id };
  if (!job) return { state: 'wait', reason: 'the job has not started' };
  if (job.status === 'completed')
    return { state: 'finished', reason: `the job ended (${job.conclusion ?? 'no conclusion'}) without uploading ${name}` };
  return { state: 'wait', reason: `the job is ${job.status ?? 'in an unknown state'}` };
}

/** `--flag value` pairs and bare `--flag`s. */
export function parseArgs(argv) {
  const args = { fresh: false };
  for (let i = 0; i < argv.length; i++) {
    const flag = argv[i];
    if (flag === '--fresh') args.fresh = true;
    else if (flag === '--job' || flag === '--artifact' || flag === '--timeout' || flag === '--poll') args[flag.slice(2)] = argv[++i];
    else throw new Error(`unknown argument ${flag}`);
  }
  if (!args.job || !args.artifact) throw new Error('--job and --artifact are required');
  const timeout = Number(args.timeout ?? 60);
  if (!Number.isFinite(timeout) || timeout < 0) throw new Error(`bad --timeout ${args.timeout}`);
  const poll = Number(args.poll ?? POLL_SECONDS);
  if (!Number.isFinite(poll) || poll < 1 || poll > SLOW_POLL_SECONDS) throw new Error(`bad --poll ${args.poll}`);
  return { job: args.job, artifact: args.artifact, timeout, poll, fresh: args.fresh };
}

/**
 * Polls until the artifact is there, the job ended without it, or the timeout. Every `poll` seconds (POLL_SECONDS
 * unless given) for the first ten minutes, then every SLOW_POLL_SECONDS: each round is two requests, and the
 * repository's GITHUB_TOKENs share 1,000 requests an hour, so a 45-minute wait at 15 s costs about 220.
 * A job that finished is read once more after FINISH_GRACE_SECONDS, so an upload the artifact list did not show yet
 * still counts.
 * @param {{ job: string, artifact: string, timeout: number, poll?: number, fresh: boolean }} args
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
    if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
    return response.json();
  };
  const start = now();
  const deadline = start + args.timeout * 1000;
  let finishedOnce = false;
  for (;;) {
    let verdict = null;
    try {
      // The job first: an artifact uploaded before the job was seen finished is in the list read after it.
      const { jobs = [] } = await get(`${runPath}/jobs?filter=latest&per_page=100`);
      const job = jobs.find((candidate) => candidate.name === args.job) ?? null;
      const { artifacts = [] } = await get(`${runPath}/artifacts?name=${encodeURIComponent(args.artifact)}&per_page=100`);
      verdict = judgeRound({ job, artifacts, name: args.artifact, fresh: args.fresh });
    } catch (error) {
      log(`A request failed (${error instanceof Error ? error.message : error}); retrying`);
    }
    if (verdict?.state === 'found') return { found: true, id: verdict.id, finished: false, reason: `${args.artifact} is artifact ${verdict.id}` };
    if (verdict?.state === 'finished') {
      if (finishedOnce) return { found: false, finished: true, reason: verdict.reason };
      finishedOnce = true;
    }
    if (now() >= deadline)
      return { found: false, finished: false, reason: `no ${args.artifact} after ${args.timeout} s (${verdict?.reason ?? 'the requests failed'})` };
    const waited = (now() - start) / 1000;
    const pause = finishedOnce ? FINISH_GRACE_SECONDS : waited < 600 ? (args.poll ?? POLL_SECONDS) : SLOW_POLL_SECONDS;
    if (!finishedOnce) log(`Waiting for ${args.artifact} from ${args.job}: ${verdict?.reason ?? 'no answer yet'}`);
    await sleep(Math.min(pause * 1000, Math.max(0, deadline - now())));
  }
}

export const POLL_SECONDS = 5;
export const SLOW_POLL_SECONDS = 30;
export const FINISH_GRACE_SECONDS = 5;

/** The step outputs. */
export function outputLines(result) {
  return [`found=${result.found}`, `id=${result.found ? result.id : ''}`, `finished=${result.finished}`, `reason=${result.reason.replace(/[\r\n]+/g, ' ')}`];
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
