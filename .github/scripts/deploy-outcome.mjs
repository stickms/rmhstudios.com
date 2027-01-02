/* eslint-disable no-console -- deploy outcome reporter */
/**
 * Sets the `deploy/production` commit status after a deploy run has ended, whatever way it ended (deploy-outcome.yml).
 *
 * deploy.yml's release-completion reports a release while it happens, but it only runs once a release was sent to the
 * host, and a newer push cancels it with the rest of its run while the host carries on. So a blocked deploy left the
 * commit without any deploy status, and a release that failed on the host after such a cancel was never reported. This
 * runs in a workflow nothing cancels. Node builtins only: it holds the webhook secret.
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { awaitBake, awaitRelease, webhookRequest } from './release-webhook.mjs';

const CONTEXT = 'deploy/production';
/** The step of deploy-gate and release-promoted that sends the release. */
const TRIGGER_STEP = 'Trigger VPS deploy (webhook listener)';
/** The jobs that send a release. They also fail when a job before them was cancelled, so they never name the cause. */
const SENDERS = new Set(['deploy-gate', 'release-promoted']);
/** Jobs whose failure blocks no release: one watches it, the other runs after it. */
const AFTER_RELEASE = /^(release-completion|cache-maintenance)( \/ |$)/;
const failed = (job) => job.conclusion === 'failure' || job.conclusion === 'timed_out';

/**
 * What a completed run says by itself: `release` (ask the host about this id), `done` (release-completion reported it
 * to its end) or the status to post. `superseded` marks a run that only lost to a newer one.
 */
export function classifyRun(run, jobs, newerRun) {
  for (const job of jobs) {
    const trigger = SENDERS.has(job.name) && job.steps?.find((step) => step.name === TRIGGER_STEP);
    // A failed or cancelled trigger may still have reached the host: its journal knows.
    if (!trigger || !['success', 'failure', 'cancelled'].includes(trigger.conclusion)) continue;
    if (jobs.some((other) => other.name === 'release-completion' && other.conclusion === 'success'))
      return { done: true };
    return { release: `release-${run.id}-${job.run_attempt ?? run.run_attempt ?? 1}` };
  }
  const blocked = (what) => ({ state: 'failure', description: `Blocked: ${what}; nothing shipped` });
  const names = (list) =>
    `${list
      .slice(0, 2)
      .map((job) => job.name)
      .join(', ')}${list.length > 2 ? ` and ${list.length - 2} more` : ''} failed`;
  const causes = jobs.filter((job) => failed(job) && !SENDERS.has(job.name) && !AFTER_RELEASE.test(job.name));
  if (causes.length > 0) return blocked(names(causes));
  if (run.conclusion === 'cancelled') {
    return newerRun
      ? { superseded: true, state: 'success', description: 'Not deployed: replaced by a newer deploy' }
      : { state: 'error', description: 'Cancelled; nothing shipped' };
  }
  const senders = jobs.filter((job) => failed(job) && SENDERS.has(job.name));
  if (senders.length > 0) return blocked(names(senders));
  if (run.conclusion !== 'success') return blocked(`the deploy run ended ${run.conclusion}`);
  return { state: 'success', description: 'Nothing to deploy: no image change' };
}

/** The status for the phase the host's journal ends in. The wording is release-completion's. */
export function hostStatus(state) {
  switch (state.phase) {
    case 'success':
      return { state: 'success', description: 'Deployed' };
    case 'superseded':
      return { state: 'success', description: 'Skipped: a newer release was already live' };
    case 'rolledback':
      return { state: 'failure', description: 'Rolled back to the previous release' };
    case 'bake-rolledback':
      return { state: 'failure', description: 'Rolled back during the bake, after validation' };
    case 'bake-rollback-failed':
      return { state: 'failure', description: 'Bake failed after validation; rollback failed' };
    default:
      return { state: 'failure', description: 'Deploy failed on the host' };
  }
}

async function askHost(id, request, wait, log) {
  let phase = 'none';
  let errors = 0;
  const watched = async (payload) => {
    let result;
    try {
      result = await request(payload);
      errors = 0;
    } catch (error) {
      // The wait can last an hour: one lost answer must not end it, five in a row do.
      if (++errors >= 5) throw error;
      return { status: 0, text: '' };
    }
    try {
      if (result.status === 200) phase = JSON.parse(result.text).phase ?? phase;
    } catch {
      // awaitRelease reports an answer that is not JSON.
    }
    return result;
  };
  const options = { ...wait, request: watched, log };
  try {
    const state = await awaitRelease(id, options);
    if (!state) return { state: 'failure', description: 'The VPS did not take the release' };
    return hostStatus(state.phase === 'success' ? await awaitBake(id, options) : state);
  } catch (error) {
    log(`::warning::${error instanceof Error ? error.message : error}`);
    // Validated, so live, though the end of its bake was not seen.
    if (phase === 'success')
      return { state: 'success', description: 'Validated; bake outcome unknown: see the Discord deploy card' };
    return { state: 'error', description: `No result from the VPS (last phase: ${phase})` };
  }
}

/** Works out the run's outcome and posts it, unless a later run has reported on the commit since. */
export async function reportOutcome({ run, github, request = webhookRequest, wait = {}, log = console.log }) {
  const { jobs } = await github(`actions/runs/${run.id}/jobs?per_page=100`);
  const { workflow_runs: runs } = await github('actions/workflows/deploy.yml/runs?branch=main&per_page=20');
  const newerRun = runs.some((other) => other.run_number > run.run_number);
  let outcome = classifyRun(run, jobs, newerRun);
  if (outcome.done) return log('release-completion already reported this release.');
  if (outcome.release) outcome = await askHost(outcome.release, request, wait, log);

  // Newest first. Read after the wait above, which can outlast another run for the same commit.
  const statuses = await github(`commits/${run.head_sha}/statuses?per_page=100`);
  const current = statuses.find((status) => status.context === CONTEXT);
  const by = Number(/\/actions\/runs\/(\d+)/.exec(current?.target_url ?? '')?.[1] ?? 0);
  if (by > run.id) return log(`Run ${by} has reported on this commit since; leaving its status.`);
  let { description } = outcome;
  if (by !== run.id && current?.state === 'success') {
    // An earlier run shipped this commit: this one was a redeploy (new translations, or by hand).
    if (outcome.superseded) return log('The commit was deployed already; leaving its status.');
    description = description.replace(
      /^Blocked: (.*); nothing shipped$/,
      'Redeploy blocked: $1; the earlier release still serves',
    );
  }
  description = description.slice(0, 140);
  if (by === run.id && current.state === outcome.state && current.description === description)
    return log('Already reported.');
  log(`${CONTEXT} -> ${outcome.state} (${description})`);
  await github(`statuses/${run.head_sha}`, {
    state: outcome.state,
    context: CONTEXT,
    description,
    target_url: run.html_url,
  });
}

async function main() {
  const { workflow_run: run } = JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8'));
  const github = async (path, body) => {
    const response = await fetch(`${process.env.GITHUB_API_URL}/repos/${process.env.GITHUB_REPOSITORY}/${path}`, {
      method: body ? 'POST' : 'GET',
      body: body && JSON.stringify(body),
      signal: globalThis.AbortSignal.timeout(30_000),
      headers: { Accept: 'application/vnd.github+json', Authorization: `Bearer ${process.env.GH_TOKEN}` },
    });
    if (!response.ok) throw new Error(`GitHub returned HTTP ${response.status} for ${path}`);
    return response.json();
  };
  // A release can queue behind another for 45 minutes (deploy.sh LOCK_WAIT_SECONDS) before its own deploy. One the
  // journal does not know after two minutes never reached the host.
  await reportOutcome({ run, github, wait: { pollMs: 10_000, timeoutMs: 65 * 60_000, unknownMs: 2 * 60_000 } });
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  main().catch((error) => {
    console.error(`::error::${error.message}`);
    process.exitCode = 1;
  });
}
