/* eslint-disable no-console -- release lifecycle reporter */
import { createHmac } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export async function webhookRequest(payload, env = process.env, { anyStatus = false, timeoutMs = 30_000 } = {}) {
  const body = JSON.stringify(payload);
  const signature = createHmac('sha256', env.WEBHOOK_SECRET).update(body).digest('hex');
  const response = await fetch(env.DEPLOY_WEBHOOK_URL, {
    method: 'POST',
    body,
    signal: globalThis.AbortSignal.timeout(timeoutMs),
    headers: {
      'Content-Type': 'application/json',
      'X-Hub-Signature-256': `sha256=${signature}`,
      'X-Discord-Msg-Id': env.DISCORD_MSG_ID || '',
    },
  });
  const text = await response.text();
  if (!anyStatus && !response.ok && response.status !== 404)
    throw new Error(`Release webhook returned HTTP ${response.status}: ${text.slice(0, 300)}`);
  return { status: response.status, text };
}
/**
 * The phases a host release ends in (deploy/release-state.mjs TERMINAL_PHASES, plus `rolledback`, which deploy.sh
 * always follows with its exit). `bake-rolledback` and `bake-rollback-failed` come after `success` when the web bake,
 * which runs on after the release is validated, rolls back: a poll can see them without ever seeing the `success`.
 */
export const RELEASE_END_PHASES = new Set([
  'success',
  'fail',
  'rolledback',
  'superseded',
  'bake-rolledback',
  'bake-rollback-failed',
]);
/** A rollback in the bake that outlived the release's `success` (release-state.mjs POST_VALIDATED_PHASES). */
export const BAKE_ROLLBACK_PHASES = new Set(['bake-rolledback', 'bake-rollback-failed']);
async function readRelease(id, request) {
  const result = await request({ action: 'status', release_id: id });
  if (result.status !== 200) return null;
  try {
    return JSON.parse(result.text);
  } catch {
    throw new Error('Listener must be upgraded before enabling release completion tracking');
  }
}
export async function awaitRelease(
  id,
  { timeoutMs = 15 * 60_000, pollMs = 10_000, request = webhookRequest } = {},
) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const state = await readRelease(id, request);
    if (state) {
      console.log(`Release ${id}: ${state.phase}`);
      if (RELEASE_END_PHASES.has(state.phase)) {
        if (process.env.GITHUB_STEP_SUMMARY) {
          const rows = state.events
            .map((event) => `| ${event.phase} | ${new Date(event.at).toISOString()} |`)
            .join('\n');
          appendFileSync(
            process.env.GITHUB_STEP_SUMMARY,
            `### Release ${id}\n\n| Phase | UTC |\n| --- | --- |\n${rows}\n`,
          );
        }
        return state;
      }
    }
    await new Promise((done) => setTimeout(done, pollMs));
  }
  throw new Error('Host release did not complete within 15 minutes');
}
/**
 * After a `success`, waits for the end of the web bake that may still be running (the journal's `bake: running`,
 * deploy.sh DEPLOY_ASYNC_BAKE): until `bake` names its end (`passed`, `cut-short`) or the release moves on to a
 * post-validated rollback phase. A journal without a running bake (the bake ended before `validated`, or a host from
 * before the field) returns at once. Returns the last state read.
 */
export async function awaitBake(
  id,
  { timeoutMs = 10 * 60_000, pollMs = 5_000, request = webhookRequest } = {},
) {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const state = await readRelease(id, request);
    if (state) {
      if (BAKE_ROLLBACK_PHASES.has(state.phase)) {
        console.log(`Release ${id}: ${state.phase} (the web rolled back during its bake, after the release was validated)`);
        return state;
      }
      if (state.bake !== 'running') {
        console.log(`Release ${id}: ${state.phase}, bake ${state.bake ?? 'ended before validation'}`);
        return state;
      }
      console.log(`Release ${id}: ${state.phase}, bake still running`);
    }
    if (Date.now() >= deadline) throw new Error(`The web bake of ${id} did not end within ${Math.round(timeoutMs / 60_000)} minutes`);
    await new Promise((done) => setTimeout(done, pollMs));
  }
}
/** Exposes the phase the host ended in as a step output, so the workflow can tell a success from a superseded release. */
export function publishPhase(state, outputFile = process.env.GITHUB_OUTPUT) {
  if (outputFile) appendFileSync(outputFile, `phase=${state.phase}\n`);
}
/**
 * Asks the host to pull this run's images now (webhook-server.cjs `prefetch`, deploy/prefetch-images.sh), as soon as
 * the build job has pushed them, so the deploy that follows after the CI gate finds them on disk. Best effort by
 * design: whatever happens it only prints, and it never throws, so a prefetch can never fail or slow a build.
 * Returns what happened, for the tests: accepted, stale-listener, refused, skipped or error.
 */
export async function requestPrefetch(env = process.env, request = webhookRequest, log = console.log) {
  const warn = (message) => log(`::warning::Image prefetch: ${message}`);
  const restart =
    'the host listener predates the prefetch action. Restart it once from the current checkout ' +
    '(copy webhook-server.cjs over and restart its unit between deploys; deploy/README.md). Deploys are unaffected.';
  try {
    if (!env.DEPLOY_WEBHOOK_URL || !env.WEBHOOK_SECRET) {
      warn('DEPLOY_WEBHOOK_URL or WEBHOOK_SECRET is not set; skipped.');
      return 'skipped';
    }
    const digest = /^sha256:[0-9a-f]{64}$/;
    if (!digest.test(env.WEB_DIGEST || '') || !digest.test(env.FULL_DIGEST || '')) {
      warn('WEB_DIGEST and FULL_DIGEST must both be sha256 digests; skipped.');
      return 'skipped';
    }
    const exchange = digest.test(env.EXCHANGE_DIGEST || '') ? env.EXCHANGE_DIGEST : undefined;
    const id = `release-prefetch-${env.GITHUB_RUN_ID}-${env.GITHUB_RUN_ATTEMPT}`;
    const result = await request(
      { action: 'prefetch', release_id: id, web_digest: env.WEB_DIGEST, full_digest: env.FULL_DIGEST, exchange_digest: exchange },
      env,
      { anyStatus: true, timeoutMs: 15_000 },
    );
    if (result.status === 202) {
      log(`Prefetch ${id} accepted: the host is pulling the images now.`);
      return 'accepted';
    }
    // A listener from before this action falls through to its push handling and answers 200 "Ignored" (the request
    // carries no ref); a 400 or 404 means the same from a listener that rejects what it does not know.
    if ((result.status === 200 && /ignored/i.test(result.text)) || result.status === 400 || result.status === 404) {
      warn(`HTTP ${result.status} (${result.text.slice(0, 120)}): ${restart}`);
      return 'stale-listener';
    }
    warn(`HTTP ${result.status} (${result.text.slice(0, 120)}); the deploy pulls the images itself.`);
    return 'refused';
  } catch (error) {
    warn(`${error instanceof Error ? error.message : error}; the deploy pulls the images itself.`);
    return 'error';
  }
}
async function main(action) {
  if (action === 'prefetch') {
    await requestPrefetch();
    return;
  }
  const id = `release-${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT}`;
  if (action === 'trigger') {
    const result = await webhookRequest({
      ref: process.env.COMMIT_REF,
      after: process.env.COMMIT_SHA,
      release_id: id,
      images: { web: process.env.WEB_DIGEST, full: process.env.FULL_DIGEST, exchange: process.env.EXCHANGE_DIGEST || undefined },
    });
    if (result.status === 404) throw new Error('Deployment webhook was not found');
    console.log(`Release ${id} accepted. Host completion is reported separately.`);
    return;
  }
  if (action === 'status') {
    // One-shot, read-only: what does the host's journal say about each release id? (release-status.yml)
    for (const rid of String(process.env.RELEASE_IDS || '')
      .split(/[\s,]+/)
      .filter(Boolean)) {
      const result = await webhookRequest({ action: 'status', release_id: rid });
      let state = null;
      try {
        state = JSON.parse(result.text);
      } catch {
        // A listener that predates the status action answers in plain text.
      }
      console.log(
        `\n${rid}: HTTP ${result.status}, phase ${state ? state.phase : result.text.slice(0, 120)}${state && state.bake ? `, bake ${state.bake}` : ''}`,
      );
      for (const event of (state && state.events) || [])
        console.log(`  ${new Date(event.at).toISOString()}  ${event.phase}`);
    }
    return;
  }
  if (action === 'bake') {
    // After `wait` returned success (and the workflow set Deployed): the bake that went on after validation. A rollback
    // in it fails this step, and the workflow corrects the deploy status from its phase output.
    const state = await awaitBake(id);
    publishPhase(state);
    if (BAKE_ROLLBACK_PHASES.has(state.phase)) throw new Error(`Host release ended after validation: ${state.phase}`);
    return;
  }
  if (action !== 'wait' && action !== 'rollback')
    throw new Error('Expected trigger, wait, bake, rollback, status or prefetch');
  const state = await awaitRelease(id);
  publishPhase(state);
  if (action === 'wait') {
    if (state.phase !== 'success' && state.phase !== 'superseded')
      throw new Error(`Host release ended: ${state.phase}`);
    return;
  }
  // Only a release that actually went live can need undoing: a failed or
  // self-rolled-back one already left the previous release serving.
  if (state.phase !== 'success') {
    console.log(`Release ${id} ended ${state.phase}; nothing to roll back.`);
    return;
  }
  const result = await webhookRequest({
    action: 'rollback',
    release_id: id,
    reason: process.env.ROLLBACK_REASON || 'post-deploy verification failed',
  });
  if (result.status !== 202)
    throw new Error(`Rollback not accepted (HTTP ${result.status}): ${result.text}`);
  console.log(`Rollback of ${id} accepted; the host restores the previous release.`);
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  main(process.argv[2]).catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
