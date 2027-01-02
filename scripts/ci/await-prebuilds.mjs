/**
 * Waits, inside a workflow run, until the run's `prebuild (<part>)` jobs are all done, without `needs:` on them, so
 * that the waiting job builds Vite meanwhile (candidate-image.yml and deploy.yml, `build`). It runs beside a write
 * token, so it imports node builtins only.
 *
 *   node scripts/ci/await-prebuilds.mjs --count <jobs> --timeout <seconds>
 *
 * It polls the run's jobs (GET /actions/runs/{id}/jobs, which needs `actions: read`). Exits 0 once `count` of them
 * succeeded; 1 as soon as one ended in any other way, or when the timeout ran out. A request that fails is retried.
 */
import { resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { pathToFileURL } from 'node:url';

export const POLL_SECONDS = 10;

/**
 * One round's verdict from the run's jobs.
 * @param {Array<{ name: string, status: string, conclusion: string | null }>} jobs
 * @param {number} count
 * @returns {{ state: 'done' | 'wait' | 'failed', reason: string }}
 */
export function judge(jobs, count) {
  const prebuilds = jobs.filter((job) => job.name.startsWith('prebuild ('));
  const ended = prebuilds.filter((job) => job.status === 'completed');
  const failed = ended.filter((job) => job.conclusion !== 'success');
  if (failed.length)
    return { state: 'failed', reason: failed.map((job) => `${job.name}: ${job.conclusion}`).join(', ') };
  return { state: ended.length >= count ? 'done' : 'wait', reason: `${ended.length}/${count} prebuilds done` };
}

/**
 * @param {{ count: number, timeout: number }} args
 * @param {Record<string, string | undefined>} env
 * @param {{ fetch?: typeof fetch, now?: () => number, sleep?: (ms: number) => Promise<void>, log?: (line: string) => void }} [io]
 * @returns {Promise<{ ok: boolean, reason: string }>}
 */
export async function awaitPrebuilds({ count, timeout }, env, io = {}) {
  const fetchImpl = io.fetch ?? fetch;
  const now = io.now ?? Date.now;
  const sleep = io.sleep ?? ((ms) => new Promise((done) => setTimeout(done, ms)));
  const log = io.log ?? console.log;
  const api = env.GITHUB_API_URL || 'https://api.github.com';
  const url = `${api}/repos/${env.GITHUB_REPOSITORY}/actions/runs/${env.GITHUB_RUN_ID}/jobs?filter=latest&per_page=100`;
  const deadline = now() + timeout * 1000;
  for (;;) {
    let reason;
    try {
      const response = await fetchImpl(url, {
        headers: { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: 'application/vnd.github+json' },
        signal: AbortSignal.timeout(10_000),
      });
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      const verdict = judge((await response.json()).jobs ?? [], count);
      if (verdict.state !== 'wait') return { ok: verdict.state === 'done', reason: verdict.reason };
      reason = verdict.reason;
    } catch (error) {
      reason = `a request failed (${error instanceof Error ? error.message : error})`;
    }
    if (now() >= deadline) return { ok: false, reason: `gave up after ${timeout} s: ${reason}` };
    log(`[await-prebuilds] ${reason}`);
    await sleep(POLL_SECONDS * 1000);
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const { values } = parseArgs({ options: { count: { type: 'string' }, timeout: { type: 'string' } } });
  const count = Number(values.count);
  const timeout = Number(values.timeout);
  if (!(count > 0) || !(timeout > 0)) throw new Error('--count and --timeout are required');
  const { ok, reason } = await awaitPrebuilds({ count, timeout }, process.env);
  if (ok) console.log(`[await-prebuilds] ${reason}`);
  else {
    console.error(`::error::The Rust prebuilds did not finish: ${reason}`);
    process.exitCode = 1;
  }
}
