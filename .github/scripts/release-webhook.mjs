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
 * How often the wait asks the host for the release's phase. Each ask is a signed read of one journal file that the
 * listener does not log, so 3 s costs the host nothing measurable, and deploy/production turns green within ~3 s of
 * the host's verdict (it was 10 s: ~5 s late on average).
 */
export const RELEASE_POLL_MS = 3_000;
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
  { timeoutMs = 15 * 60_000, pollMs = RELEASE_POLL_MS, request = webhookRequest } = {},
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
/**
 * Exposes the phase the host ended in as a step output, so the workflow can tell a success from a superseded release,
 * and the journal's `bake` field (`running` while the web bake outlives the success), so it posts `Deployed` only once
 * that bake has ended.
 */
export function publishPhase(state, outputFile = process.env.GITHUB_OUTPUT) {
  const bake = typeof state.bake === 'string' && /^[a-z-]{1,32}$/.test(state.bake) ? state.bake : '';
  if (outputFile) appendFileSync(outputFile, `phase=${state.phase}\nbake=${bake}\n`);
}
/**
 * Asks the host to pull this run's images now (webhook-server.cjs `prefetch`, deploy/prefetch-images.sh), as soon as
 * they exist (deploy.yml: `changes` once promotion decided, or the build job once it pushed them), so the deploy that
 * follows finds them on disk. Sending it twice in one run is harmless: the listener answers the second
 * "Prefetch already requested". Best effort by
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
/**
 * After the release ships, asks the host to drop the prefetch candidate-image.yml made for the pull request merged as
 * this commit (`prefetch-images.sh --drop-pr`): when main rebuilt its images (promotion said no), deploy.sh's
 * `consumed` rule never matches that pull request's digests, and the set would hold a slot of the host's few until it
 * expired. A promoted release consumed it already, and this finds nothing. It only ever sends action=prefetch-pr with
 * `drop: true`, which removes that pull request's prefetch tags and nothing else, never while a deploy holds its lock.
 * Best effort like requestPrefetch: it never throws. Returns accepted, skipped, refused or error.
 */
export async function requestPrefetchDrop(env = process.env, request = webhookRequest, log = console.log) {
  const say = (message) => log(`Prefetch drop: ${message}`);
  try {
    if (!/^[0-9]{1,10}$/.test(env.PR_NUMBER || '')) {
      say('no pull request merged as this commit; nothing to drop.');
      return 'skipped';
    }
    if (!env.DEPLOY_WEBHOOK_URL || !env.WEBHOOK_SECRET) {
      say('DEPLOY_WEBHOOK_URL or WEBHOOK_SECRET is not set; skipped.');
      return 'skipped';
    }
    const id = `release-prefetch-pr${env.PR_NUMBER}-drop-${env.GITHUB_RUN_ID}-${env.GITHUB_RUN_ATTEMPT}`;
    const result = await request({ action: 'prefetch-pr', drop: true, release_id: id }, env, { anyStatus: true, timeoutMs: 15_000 });
    say(`HTTP ${result.status} ${result.text.slice(0, 120)}`);
    return result.status === 202 ? 'accepted' : 'refused';
  } catch (error) {
    say(`${error instanceof Error ? error.message : error}; skipped (the host's limits expire it).`);
    return 'error';
  }
}

/** What the listener answers itself when it refuses a release (webhook-server.cjs): it started no deploy for these. */
const LISTENER_REFUSALS = new Set(['Release journal unavailable', 'Release process failed to start']);
/**
 * Whether the host can have taken a release the trigger did not see accepted.
 *   accepted  an ok answer;
 *   refused   certainly not started: any 4xx (the listener's own refusals, and an edge proxy's block, which never
 *             reached it), the listener's own 503s, or a connection that was never made;
 *   unknown   the answer was lost after the request may have reached the listener: a timeout, a dropped connection, an
 *             edge proxy's 5xx (Cloudflare's 52x include "the origin took it and did not answer in time").
 * deploy.yml counts `unknown` as shipped, so release-completion still reads the host's journal for the outcome (it
 * waits through not-found answers), and `refused` as not shipped, so nothing waits for a release that was never sent.
 * @param {{ status: number, text: string } | null} result
 * @param {unknown} [error]
 */
export function triggerDelivery(result, error) {
  if (result) {
    if (result.status >= 200 && result.status < 300) return 'accepted';
    if (result.status >= 400 && result.status < 500) return 'refused';
    if (result.status === 503 && LISTENER_REFUSALS.has(result.text.trim())) return 'refused';
    return 'unknown';
  }
  const code = /** @type {{ cause?: { code?: string } }} */ (error)?.cause?.code;
  if (code && ['ECONNREFUSED', 'ENOTFOUND', 'EAI_AGAIN', 'ENETUNREACH', 'EHOSTUNREACH'].includes(code)) return 'refused';
  return 'unknown';
}

async function main(action) {
  if (action === 'prefetch') {
    await requestPrefetch();
    return;
  }
  if (action === 'drop-prefetch') {
    await requestPrefetchDrop();
    return;
  }
  const id = `release-${process.env.GITHUB_RUN_ID}-${process.env.GITHUB_RUN_ATTEMPT}`;
  if (action === 'trigger') {
    let result = null;
    let failure;
    try {
      result = await webhookRequest(
        {
          ref: process.env.COMMIT_REF,
          after: process.env.COMMIT_SHA,
          release_id: id,
          images: { web: process.env.WEB_DIGEST, full: process.env.FULL_DIGEST, exchange: process.env.EXCHANGE_DIGEST || undefined },
        },
        process.env,
        { anyStatus: true },
      );
    } catch (error) {
      failure = error;
    }
    const delivery = triggerDelivery(result, failure);
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `delivery=${delivery}\n`);
    if (failure) throw failure;
    if (result.status === 404) throw new Error('Deployment webhook was not found');
    if (delivery !== 'accepted') {
      const lost = delivery === 'unknown' ? ' The answer may have been lost after the host took it; release-completion reads its journal.' : '';
      throw new Error(`Release webhook returned HTTP ${result.status}: ${result.text.slice(0, 300)}.${lost}`);
    }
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
    // After `wait` returned success with the bake still running (the workflow posted "Validated; web bake running"):
    // the bake that went on after validation. A rollback in it fails this step; the workflow sets the deploy status
    // from its outcome and phase output.
    const state = await awaitBake(id);
    publishPhase(state);
    if (BAKE_ROLLBACK_PHASES.has(state.phase)) throw new Error(`Host release ended after validation: ${state.phase}`);
    return;
  }
  if (action !== 'wait' && action !== 'rollback')
    throw new Error('Expected trigger, wait, bake, rollback, status, prefetch or drop-prefetch');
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
