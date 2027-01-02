/** Durable release identity. The deployment flock serializes writers. No secrets are recorded. */
import { closeSync, existsSync, fsyncSync, mkdirSync, openSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { resolve, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const releaseIdPattern = /^[a-zA-Z0-9][a-zA-Z0-9_-]{0,95}$/;
const shaPattern = /^[a-f0-9]{40}$/;
export function readState(dir, name) {
  if (!releaseIdPattern.test(name)) throw new Error('Invalid release identity');
  const file = join(dir, `${name}.json`);
  return existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : null;
}
function atomicWrite(dir, name, value) {
  mkdirSync(dir, { recursive: true });
  const file = join(dir, `${name}.json`);
  const temporary = `${file}.${process.pid}.tmp`;
  const fd = openSync(temporary, 'w', 0o600);
  try {
    writeFileSync(fd, `${JSON.stringify(value)}\n`);
    fsyncSync(fd);
  } finally { closeSync(fd); }
  renameSync(temporary, file);
  if (process.platform !== 'win32') {
    const directory = openSync(dir, 'r');
    try { fsyncSync(directory); } finally { closeSync(directory); }
  }
}
/**
 * Phases after which deploy.sh never records again for the same release id:
 * `success` and `fail` are written by update_deploy_status, which is always
 * followed by exit (and DEPLOY_REPORTED=1 keeps the exit trap from adding a
 * `fail`); `superseded` is followed by `exit 0`. A rollback of a successful
 * release runs under a NEW id (the post-deploy guard unsets DEPLOY_RELEASE_ID;
 * the webhook uses `release-rollback-…`), and the webhook refuses an id the
 * journal already holds. So a write after one of these can only come from a
 * second process reusing the id, and must not rewrite the outcome CI reads.
 *
 * `success` itself may be followed by one post-validated phase (POST_VALIDATED_PHASES, below), which ends the
 * release again.
 *
 * `rolledback` is deliberately NOT terminal: a web auto-rollback records it
 * twice (hotswap-web.sh's `::deploy-event::rolledback`, then
 * `update_deploy_status rolledback`, a bare call under `set -e`), and a lost
 * hotswap exit code turns the second record into `fail`.
 */
export const TERMINAL_PHASES = new Set(['success', 'fail', 'superseded', 'bake-rolledback', 'bake-rollback-failed']);
/**
 * The one way a release goes on after `success`. deploy.sh records the release validated and successful once its
 * smoke gate and health checks pass, while the web bake runs on (DEPLOY_ASYNC_BAKE). A rollback in that bake is
 * recorded as one of these, and only directly after `success`; each is terminal. `bake-rolledback`: the previous
 * release serves again (deploy.sh also runs `restore`), so `last-successful` goes back to what it was before this
 * release's `success`: the guard's rollback target and the migration policy must not name a release that rolled back.
 * `bake-rollback-failed`: the old container could not take traffic back, this release still serves, a human is paged.
 */
export const POST_VALIDATED_PHASES = new Set(['bake-rolledback', 'bake-rollback-failed']);
export function recordRelease(dir, id, sha, phase, now = Date.now()) {
  if (!releaseIdPattern.test(id) || !id.startsWith('release-') || !shaPattern.test(sha)) throw new Error('Invalid release identity');
  if (!/^[a-z][a-z0-9-]{0,47}$/.test(phase)) throw new Error('Invalid release phase');
  const existing = readState(dir, id);
  if (existing && existing.sha !== sha) throw new Error('Release SHA cannot change');
  const postValidated = POST_VALIDATED_PHASES.has(phase);
  if (postValidated && existing?.phase !== 'success') throw new Error(`${phase} follows only success (release is ${existing?.phase ?? 'unknown'})`);
  if (existing && TERMINAL_PHASES.has(existing.phase) && !postValidated) throw new Error(`Release already ended (${existing.phase}); refusing ${phase}`);
  const state = existing ?? { id, sha, requestedAt: Number(process.env.DEPLOY_REQUESTED_AT || Math.floor(now / 1000)) * 1000, previous: readState(dir, 'live'), events: [] };
  // A queued request may outlive another deployment. Its rollback snapshot must
  // describe the release serving when it acquires the lock, not when it queued.
  if (phase === 'lock-acquired') state.previous = readState(dir, 'live');
  state.phase = phase;
  state.updatedAt = now;
  state.events.push({ phase, at: now });
  for (const [key, env] of [['webDigest', 'RELEASE_WEB_DIGEST'], ['fullDigest', 'RELEASE_FULL_DIGEST'], ['configurationHash', 'RELEASE_CONFIG_HASH']]) {
    const value = process.env[env];
    if (value && /^[a-zA-Z0-9/_.:@-]{1,256}$/.test(value)) state[key] = value;
  }
  // The web bake still runs after this success (deploy.sh RELEASE_BAKE_PENDING=1): CI waits for its end, recordBakeEnd
  // or a post-validated phase, before it leaves the commit's deploy status at Deployed.
  if (phase === 'success' && process.env.RELEASE_BAKE_PENDING === '1') state.bake = 'running';
  if (postValidated) {
    state.bake = phase === 'bake-rolledback' ? 'rolledback' : 'rollback-failed';
    state.bakeEndedAt = now;
  }
  const live = phase === 'success' ? readState(dir, 'live') : null;
  // Kept so a post-validated bake rollback can put it back.
  if (live?.id === id) state.previousSuccessful = readState(dir, 'last-successful');
  atomicWrite(dir, id, state);
  if (live?.id === id) atomicWrite(dir, 'last-successful', live);
  if (phase === 'bake-rolledback' && readState(dir, 'last-successful')?.id === id) {
    if (state.previousSuccessful) atomicWrite(dir, 'last-successful', state.previousSuccessful);
    else rmSync(join(dir, 'last-successful.json'), { force: true });
  }
  return state;
}
/**
 * One timed step of a release (deploy.sh's step_start/step_done), so a slow stage can be attributed without reading
 * webhook.log: the migrate stage splits into the migration check and the pool sizing, the health stage into the join,
 * the second look and the best-effort tail. Appended to `steps`, beside the phase events; it never changes the phase
 * (`updatedAt` stays the time of the last phase), and like a phase it is refused once the release has ended.
 */
export function recordStep(dir, id, sha, name, seconds, now = Date.now()) {
  if (!releaseIdPattern.test(id) || !id.startsWith('release-') || !shaPattern.test(sha)) throw new Error('Invalid release identity');
  if (!/^[a-z][a-z0-9-]{0,47}$/.test(name)) throw new Error('Invalid step name');
  if (!/^\d{1,6}$/.test(String(seconds))) throw new Error('Invalid step duration');
  const state = readState(dir, id);
  if (!state) throw new Error('Unknown release');
  if (state.sha !== sha) throw new Error('Release SHA cannot change');
  if (TERMINAL_PHASES.has(state.phase)) throw new Error(`Release already ended (${state.phase}); refusing step ${name}`);
  state.steps = [...(state.steps ?? []), { name, seconds: Number(seconds), at: now }];
  atomicWrite(dir, id, state);
  return state;
}
/** How a bake that outlived `success` can pass: in full, or cut short by a waiting newer release. */
export const BAKE_END_OUTCOMES = new Set(['passed', 'cut-short']);
/**
 * The end of a web bake that went on after the release's `success` (`bake: running`, above) without a rollback. It is
 * not a phase (the release has already ended in `success`, and a rollback would be the post-validated phase instead):
 * it sets `bake` and `bakeEndedAt`, which CI's release wait reads (.github/scripts/release-webhook.mjs awaitBake).
 * Refused unless the release is a `success` whose bake is still running, so it cannot hide a later rollback.
 */
export function recordBakeEnd(dir, id, sha, outcome, now = Date.now()) {
  if (!releaseIdPattern.test(id) || !id.startsWith('release-') || !shaPattern.test(sha)) throw new Error('Invalid release identity');
  if (!BAKE_END_OUTCOMES.has(outcome)) throw new Error('Invalid bake outcome');
  const state = readState(dir, id);
  if (!state) throw new Error('Unknown release');
  if (state.sha !== sha) throw new Error('Release SHA cannot change');
  if (state.phase !== 'success' || state.bake !== 'running') throw new Error(`No bake is running after success (release is ${state.phase}, bake ${state.bake ?? 'none'})`);
  state.bake = outcome;
  state.bakeEndedAt = now;
  atomicWrite(dir, id, state);
  return state;
}
/**
 * The `memory` lines of the step file (deploy/stages/host-memory.sh), in MB: `memory host <total> <available> <swap
 * total> <swap used>` and `memory <container> <limit> <used> <anon> <peak>`, with `-` for a number the host could not
 * read (null here). Null when there is no host line.
 */
function parseMemory(lines) {
  let host = null;
  const containers = [];
  for (const line of lines) {
    const match = /^memory ([a-zA-Z0-9][\w.-]{0,63})((?: (?:\d{1,9}|-)){4})$/.exec(String(line).trim());
    if (!match) continue;
    const [a, b, c, d] = match[2].trim().split(' ').map((value) => (value === '-' ? null : Number(value)));
    if (match[1] === 'host') host = { totalMb: a, availableMb: b, swapTotalMb: c, swapUsedMb: d };
    else containers.push({ name: match[1], limitMb: a, usedMb: b, anonMb: c, peakMb: d });
  }
  return host && { ...host, containers };
}
/**
 * Several timed steps in one write: deploy.sh collects its step timings in a file (`<name> <seconds> <at ms>` per line)
 * and journals them with one node start just before `validated` (or the failure it reports), instead of one
 * read-modify-write with two fsyncs per step on the path to `validated`. A malformed line is skipped, never the batch;
 * the batch as a whole is refused, like a single step, once the release has ended.
 */
export function recordSteps(dir, id, sha, lines, now = Date.now()) {
  if (!releaseIdPattern.test(id) || !id.startsWith('release-') || !shaPattern.test(sha)) throw new Error('Invalid release identity');
  const steps = [];
  const memory = parseMemory(lines);
  for (const line of lines) {
    const [name, seconds, at] = String(line).trim().split(/\s+/);
    if (!/^[a-z][a-z0-9-]{0,47}$/.test(name ?? '') || !/^\d{1,6}$/.test(seconds ?? '')) continue;
    // A step cannot have ended after the write that records it. The times come from `date` in other processes, and a
    // wall clock adjusted between that reading and this one (NTP stepping a VM's clock) could otherwise put a step
    // after the result recorded next.
    steps.push({ name, seconds: Number(seconds), at: /^\d{1,15}$/.test(at ?? '') ? Math.min(Number(at), now) : now });
  }
  const state = readState(dir, id);
  if (!state) throw new Error('Unknown release');
  if (state.sha !== sha) throw new Error('Release SHA cannot change');
  if (TERMINAL_PHASES.has(state.phase)) throw new Error(`Release already ended (${state.phase}); refusing ${steps.length} steps`);
  if (memory) state.memory = memory;
  else if (steps.length === 0) return state;
  // Background jobs (the niced best-effort tail among them) append to the batch file as they end, and one can be
  // descheduled between reading the clock and writing its line: keep the journal in the order the steps ended.
  state.steps = [...(state.steps ?? []), ...steps].sort((a, b) => a.at - b.at);
  atomicWrite(dir, id, state);
  return state;
}
export function promoteRelease(dir, id, expectedLiveId) {
  const state = readState(dir, id);
  if (!state) throw new Error('Unknown release');
  const live = readState(dir, 'live');
  if ((live?.id ?? '') !== expectedLiveId && live?.id !== id) throw new Error('Live release changed');
  atomicWrite(dir, 'live', { id, sha: state.sha, webDigest: state.webDigest, fullDigest: state.fullDigest, at: Date.now() });
}
export function restoreRelease(dir, id) {
  if (readState(dir, 'live')?.id !== id) throw new Error('A newer release is serving; refusing stale rollback');
  const state = readState(dir, id);
  // First adoption can restore an older container whose SHA was never journaled.
  // Record unknown identity rather than claiming the failed candidate is live.
  atomicWrite(dir, 'live', state?.previous ?? { id: 'release-unknown', sha: null, at: Date.now() });
}
if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  try {
    const [action, dir, id, sha, phase] = process.argv.slice(2);
    if (action === 'record') recordRelease(dir, id, sha, phase);
    else if (action === 'step') recordStep(dir, id, sha, phase, process.argv[7]);
    else if (action === 'bake-end') recordBakeEnd(dir, id, sha, phase);
    else if (action === 'steps')recordSteps(dir, id, sha, readFileSync(phase, 'utf8').split('\n').filter(Boolean));
    else if (action === 'promote') promoteRelease(dir, id, sha ?? '');
    else if (action === 'restore') restoreRelease(dir, id);
    else if (action === 'read') process.stdout.write(String(readState(dir, id)?.[sha] ?? ''));
    else throw new Error('Unknown release-state action');
  } catch (error) {
    console.error(`release-state: ${error.message}`);
    process.exitCode = 1;
  }
}
