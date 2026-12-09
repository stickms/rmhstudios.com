/* eslint-disable no-console -- CI report */
/**
 * Delivery metrics from the deploy workflow's own history (no external service).
 *
 *   deploy frequency   successful production deploys per day
 *   lead time          merge commit → deploy workflow finished (median / p90)
 *   change failure     failed deploy runs ÷ finished runs (cancelled = superseded, excluded)
 *   time to restore    a failed run → the next successful one (median)
 *   image promotion    releases that shipped the pull request's tested images ÷ releases, and why the others were
 *                      built again (the code in promotion.mjs's notice on the `changes` job)
 *
 * "Finished" here means the CI/build/gate workflow, not the host release; the
 * host's own bake/rollback outcome is reported per release by release-webhook.
 */
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const minutes = (ms) => ms / 60_000;
function quantile(sorted, q) {
  if (!sorted.length) return null;
  return sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
}

/**
 * @param runs deploy workflow runs, any order: {conclusion, head_commit:{timestamp}, updated_at, shipped?}
 *   `shipped: false` marks a run that succeeded without deploying (docs/tests-only push: the build job was skipped).
 *   It is neither a deploy nor a restore, so it is left out entirely.
 */
export function computeDora(runs, days) {
  const finished = runs
    .filter((run) => run.shipped !== false)
    .filter((run) => run.conclusion === 'success' || run.conclusion === 'failure')
    .sort((a, b) => Date.parse(a.updated_at) - Date.parse(b.updated_at));
  const successes = finished.filter((run) => run.conclusion === 'success');
  const failures = finished.filter((run) => run.conclusion === 'failure');
  const lead = successes
    .map((run) => Date.parse(run.updated_at) - Date.parse(run.head_commit?.timestamp ?? ''))
    .filter((ms) => Number.isFinite(ms) && ms >= 0)
    .sort((a, b) => a - b);
  const restore = [];
  let failedAt = null;
  for (const run of finished) {
    if (run.conclusion === 'failure') failedAt ??= Date.parse(run.updated_at);
    else if (failedAt !== null) {
      restore.push(Date.parse(run.updated_at) - failedAt);
      failedAt = null;
    }
  }
  restore.sort((a, b) => a - b);
  const fixed = (value) => (value === null ? null : Math.round(minutes(value) * 10) / 10);
  return {
    days,
    deploys: successes.length,
    deploysPerDay: Math.round((successes.length / days) * 100) / 100,
    leadTimeMedianMin: fixed(quantile(lead, 0.5)),
    leadTimeP90Min: fixed(quantile(lead, 0.9)),
    changeFailureRate: finished.length
      ? Math.round((failures.length / finished.length) * 1000) / 1000
      : null,
    timeToRestoreMedianMin: fixed(quantile(restore, 0.5)),
  };
}

/**
 * What a run's jobs say about it: `shipped: false` when neither `build` nor `release-promoted` ran (a docs/tests-only
 * push; a promoted push skips `build`), `promoted` when release-promoted released it and false when build built it.
 */
export function classifyJobs(jobs) {
  const byName = (name) => jobs.find((job) => job.name === name);
  const build = byName('build');
  const promotedJob = byName('release-promoted');
  const ran = (job) => job && job.conclusion !== 'skipped';
  const out = {};
  if (!ran(build) && !ran(promotedJob) && build) out.shipped = false;
  if (ran(promotedJob)) out.promoted = true;
  else if (ran(build)) out.promoted = false;
  return out;
}

/** The `changes` job's promotion notice (promotion.mjs reportLines) as { promoted, certain, code }, or null. */
export function parsePromotionNotice(annotations) {
  for (const annotation of annotations ?? []) {
    const match = /^promotion promoted=(true|false) certain=(true|false) code=([a-z-]+)/.exec(annotation?.message ?? '');
    if (match) return { promoted: match[1] === 'true', certain: match[2] === 'true', code: match[3] };
  }
  return null;
}

/**
 * How often a release shipped the pull request's tested images, and why the others were built again. Counts the runs
 * that shipped through either job; `code` comes from the notice, `unknown` for a run without one (older runs).
 */
export function computePromotion(runs) {
  const releases = runs.filter((run) => run.promoted === true || run.promoted === false);
  const reasons = {};
  for (const run of releases.filter((r) => r.promoted === false)) {
    const code = run.promotionCode ?? 'unknown';
    reasons[code] = (reasons[code] ?? 0) + 1;
  }
  const promoted = releases.filter((run) => run.promoted).length;
  return {
    releases: releases.length,
    promoted,
    rate: releases.length ? Math.round((promoted / releases.length) * 1000) / 1000 : null,
    reasons: Object.entries(reasons).sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1)),
  };
}

/**
 * @param {ReturnType<typeof computeDora>} metrics
 * @param {ReturnType<typeof computePromotion> | null} [promotion] adds the image promotion section
 */
export function renderMarkdown(metrics, promotion = null) {
  const show = (value, unit = '') => (value === null ? 'n/a' : `${value}${unit}`);
  const lines = [
    `### Delivery metrics — last ${metrics.days} days`,
    '',
    '| Metric | Value |',
    '| --- | --- |',
    `| Deploys | ${metrics.deploys} (${metrics.deploysPerDay}/day) |`,
    `| Lead time, merge → deployed (median / p90) | ${show(metrics.leadTimeMedianMin, ' min')} / ${show(metrics.leadTimeP90Min, ' min')} |`,
    `| Change failure rate | ${metrics.changeFailureRate === null ? 'n/a' : `${(metrics.changeFailureRate * 100).toFixed(1)}%`} |`,
    `| Time to restore (median) | ${show(metrics.timeToRestoreMedianMin, ' min')} |`,
    '',
  ];
  if (promotion) {
    lines.push(
      `#### Image promotion — ${promotion.promoted} of ${promotion.releases} releases shipped the pull request's tested images (${
        promotion.rate === null ? 'n/a' : `${(promotion.rate * 100).toFixed(1)}%`
      })`,
      '',
    );
    if (promotion.reasons.length) {
      lines.push('| Built again because (promotion.mjs code) | Releases |', '| --- | --- |');
      for (const [code, count] of promotion.reasons) lines.push(`| \`${code}\` | ${count} |`);
      lines.push('');
    }
  }
  return lines.join('\n');
}

async function fetchRuns(days, env = process.env) {
  const since = new Date(Date.now() - days * 86_400_000).toISOString().slice(0, 10);
  const runs = [];
  for (let page = 1; page <= 10; page++) {
    const url = `https://api.github.com/repos/${env.GITHUB_REPOSITORY}/actions/workflows/deploy.yml/runs?branch=main&event=push&status=completed&created=%3E%3D${since}&per_page=100&page=${page}`;
    const response = await fetch(url, {
      headers: {
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        Accept: 'application/vnd.github+json',
      },
      signal: globalThis.AbortSignal.timeout(30_000),
    });
    if (!response.ok) throw new Error(`GitHub API ${response.status}`);
    const batch = (await response.json()).workflow_runs ?? [];
    runs.push(...batch);
    if (batch.length < 100) break;
  }
  await markUnshipped(runs, env);
  return runs;
}

/**
 * Reads each finished run's jobs (classifyJobs): a successful run in which neither `build` nor `release-promoted` ran
 * never deployed anything and is flagged `shipped: false`; a released run is marked `promoted` or not. For a run that
 * was built again, the `changes` job's promotion notice says why (`promotionCode`).
 */
async function markUnshipped(runs, env) {
  const get = (path) =>
    fetch(`https://api.github.com/repos/${env.GITHUB_REPOSITORY}/${path}`, {
      headers: {
        Authorization: `Bearer ${env.GITHUB_TOKEN}`,
        Accept: 'application/vnd.github+json',
      },
      signal: globalThis.AbortSignal.timeout(30_000),
    });
  const finished = runs.filter((run) => run.conclusion === 'success' || run.conclusion === 'failure');
  for (let i = 0; i < finished.length; i += 10) {
    await Promise.all(
      finished.slice(i, i + 10).map(async (run) => {
        const response = await get(`actions/runs/${run.id}/jobs?per_page=100`);
        // If the jobs cannot be read, count the run as a deploy: the pre-existing behaviour.
        if (!response.ok) return;
        const jobs = (await response.json()).jobs ?? [];
        const { shipped, promoted } = classifyJobs(jobs);
        if (shipped === false && run.conclusion === 'success') run.shipped = false;
        if (promoted !== undefined) run.promoted = promoted;
        const changes = jobs.find((job) => job.name === 'changes');
        if (promoted === false && changes?.id) {
          // A job id is its check run id. No notice (an older run, or annotations unreadable) counts as `unknown`.
          const notes = await get(`check-runs/${changes.id}/annotations?per_page=50`).catch(() => null);
          const notice = notes?.ok ? parsePromotionNotice(await notes.json()) : null;
          if (notice) run.promotionCode = notice.code;
        }
      }),
    );
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const days = Math.min(365, Math.max(1, Number(process.env.DORA_DAYS) || 30));
  fetchRuns(days)
    .then((runs) => {
      const markdown = renderMarkdown(computeDora(runs, days), computePromotion(runs));
      console.log(markdown);
      if (process.env.GITHUB_STEP_SUMMARY)
        appendFileSync(process.env.GITHUB_STEP_SUMMARY, markdown);
    })
    .catch((error) => {
      console.error(error.message);
      process.exitCode = 1;
    });
}
