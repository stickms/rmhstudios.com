import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { deployCode } from './deploy-code';

const read = (file: string) => readFileSync(resolve(import.meta.dirname, '../..', file), 'utf8');
const workflow = read('.github/workflows/deploy.yml');
const deploySh = deployCode();

/** The text of one top-level job of deploy.yml. */
function job(name: string): string {
  const from = workflow.indexOf(`\n  ${name}:\n`);
  if (from < 0) throw new Error(`deploy.yml has no ${name} job`);
  const next = workflow.slice(from + 1).search(/\n {2}[a-z][a-z0-9-]*:\n/);
  return next < 0 ? workflow.slice(from) : workflow.slice(from, from + 1 + next);
}

/** The shell of the step whose name is `step`, de-indented. */
function script(jobText: string, step: string): string {
  const lines = jobText.split('\n');
  const at = lines.findIndex((line) => line.includes(`name: ${step}`));
  const run = lines.findIndex((line, i) => i > at && /^\s+run: \|$/.test(line));
  if (at < 0 || run < 0) throw new Error(`no run script for step ${step}`);
  const out: string[] = [];
  for (const line of lines.slice(run + 1)) {
    if (line.trim() !== '' && !line.startsWith(' '.repeat(10))) break;
    out.push(line.slice(10));
  }
  return out.join('\n');
}

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/**
 * Runs a status step (the final-status one by default) with a fake `gh` and returns what it would have posted.
 * `waitBake` is the wait step's `bake` output (`running` while the web bake outlives the success).
 */
function finalStatus(outcome: string, phase: string, step = 'Set the final deploy status', waitBake = '') {
  const dir = mkdtempSync(join(tmpdir(), 'deploy-status-'));
  dirs.push(dir);
  writeFileSync(join(dir, 'gh'), `#!/bin/bash\necho "$*" >> "${dir}/calls"\n`, { mode: 0o755 });
  chmodSync(join(dir, 'gh'), 0o755);
  const result = spawnSync('/bin/bash', ['-c', script(job('release-completion'), step)], {
    env: {
      ...process.env,
      PATH: `${dir}:/usr/bin:/bin`,
      OUTCOME: outcome,
      PHASE: phase,
      WAIT_BAKE: waitBake,
      GITHUB_REPOSITORY: 'owner/repo',
      GITHUB_SHA: 'abc123',
      STATUS_URL: 'https://example.test/run',
    },
    encoding: 'utf8',
  });
  const call = existsSync(join(dir, 'calls')) ? readFileSync(join(dir, 'calls'), 'utf8') : '';
  return {
    status: result.status,
    state: /-f state=(\S+)/.exec(call)?.[1],
    description: /-f description=(.+?) -f target_url/.exec(call)?.[1],
    call,
  };
}

describe('the deploy/production commit status is set by Actions', () => {
  it.each([
    ['success', 'success', 'success', 'Deployed'],
    ['success', 'superseded', 'success', 'Skipped: a newer release was already live'],
    ['failure', 'rolledback', 'failure', 'Rolled back to the previous release'],
    ['failure', 'fail', 'failure', 'Deploy failed on the host'],
    // The host can journal a rollback in the bake after `success` before a poll ever sees the success.
    ['failure', 'bake-rolledback', 'failure', 'Rolled back during the bake, after validation'],
    ['failure', 'bake-rollback-failed', 'failure', 'Bake failed after validation; rollback failed'],
    // The host goes on with the release: deploy-outcome.yml replaces this with its result.
    ['cancelled', '', 'pending', 'Run replaced by a newer push; the VPS still has this release'],
    ['skipped', '', 'pending', 'Run replaced by a newer push; the VPS still has this release'],
    ['failure', '', 'error', 'Deploy did not complete'],
  ])('%s with phase "%s" posts %s', (outcome, phase, state, description) => {
    const posted = finalStatus(outcome, phase);
    expect(posted.status).toBe(0);
    expect(posted.state).toBe(state);
    expect(posted.description?.replace(/^'|'$/g, '')).toBe(description);
    expect(posted.call).toContain('repos/owner/repo/statuses/abc123');
    expect(posted.call).toContain('context=deploy/production');
  });

  it('uses the built-in token with only the permission it needs, on by default', () => {
    const completion = job('release-completion');
    expect(completion).toMatch(/permissions:\s+contents: read\s+statuses: write/);
    expect(completion).toContain('GH_TOKEN: ${{ github.token }}');
    // Unset means on; only an explicit 'false' turns the wait and the status off.
    expect(completion).toContain("vars.DEPLOY_WAIT_FOR_RELEASE != 'false'");
    expect(completion).toContain("needs.deploy-gate.outputs.shipped == 'true'");
  });

  it('always sets a final status, so a run cancelled by a newer push is not left "deploying"', () => {
    const completion = job('release-completion');
    const step = completion.slice(completion.indexOf('Set the final deploy status'));
    expect(step).toMatch(/if: always\(\)/);
    expect(completion).toContain('id: wait');
    expect(completion).toContain('steps.wait.outputs.phase');
  });

  it('says the bake is still running at validation, and posts Deployed only once the bake has ended', () => {
    const running = finalStatus('success', 'success', 'Set the final deploy status', 'running');
    expect(running.state).toBe('success');
    expect(running.description?.replace(/^'|'$/g, '')).toBe('Validated; web bake running');
    for (const bake of ['passed', 'cut-short', '']) {
      expect(finalStatus('success', 'success', 'Set the final deploy status', bake).description).toBe('Deployed');
    }
  });

  it('waits for the bake that outlives the success, and sets the status from how it ended', () => {
    const completion = job('release-completion');
    const wait = completion.slice(completion.indexOf('name: Wait for the web bake to end'));
    expect(wait).toMatch(/id: bake\s+if: steps\.wait\.outputs\.phase == 'success'/);
    expect(wait).toContain('release-webhook.mjs bake');
    // After the final status, so the validated release is posted as soon as the host validates.
    expect(completion.indexOf('Set the final deploy status')).toBeLessThan(completion.indexOf('Wait for the web bake to end'));
    const after = completion.slice(completion.indexOf('name: Set the deploy status after the bake'));
    // always(): a run a newer push cancels during the bake still replaces the running wording.
    expect(after).toContain("if: always() && steps.wait.outputs.phase == 'success'");
    expect(after).toContain('OUTCOME: ${{ steps.bake.outcome }}');
    const step = 'Set the deploy status after the bake';
    const unknown = 'see the Discord deploy card or release-status';
    for (const [outcome, phase, waitBake, state, description] of [
      ['success', 'success', 'running', 'success', 'Deployed'],
      ['failure', 'bake-rolledback', 'running', 'failure', 'Rolled back during the bake, after validation'],
      ['failure', 'bake-rollback-failed', 'running', 'failure', 'Bake failed after validation; rollback failed'],
      // A poll that saw the rollback first: posted whatever the wait read.
      ['failure', 'bake-rolledback', '', 'failure', 'Rolled back during the bake, after validation'],
      ['cancelled', '', 'running', 'success', `Validated; bake outcome unknown (run superseded): ${unknown}`],
      ['skipped', '', 'running', 'success', `Validated; bake outcome unknown (run superseded): ${unknown}`],
      ['failure', '', 'running', 'success', `Validated; bake outcome unknown (the wait failed): ${unknown}`],
    ] as const) {
      const posted = finalStatus(outcome, phase, step, waitBake);
      expect(posted.status, `${outcome}:${phase}`).toBe(0);
      expect(posted.state, `${outcome}:${phase}`).toBe(state);
      expect(posted.description?.replace(/^'|'$/g, ''), `${outcome}:${phase}`).toBe(description);
      expect(posted.call).toContain('context=deploy/production');
      expect(description.length).toBeLessThanOrEqual(140);
    }
    // No bake ran on after the success: Deployed was posted at validation and stands.
    for (const outcome of ['success', 'cancelled']) {
      const posted = finalStatus(outcome, '', step, 'passed');
      expect(posted.status).toBe(0);
      expect(posted.call).toBe('');
    }
  });

  it('is gone from deploy.sh, which holds no GitHub token for it', () => {
    expect(deploySh).not.toContain('set_github_status');
    expect(deploySh).not.toContain('api.github.com');
    expect(deploySh).not.toMatch(/^GITHUB_TOKEN=/m);
  });
});
