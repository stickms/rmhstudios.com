import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

const read = (file: string) => readFileSync(resolve(import.meta.dirname, '../..', file), 'utf8');
const workflow = read('.github/workflows/deploy.yml');
const deploySh = read('deploy.sh');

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

/** Runs the final-status step with a fake `gh` and returns the state and description it would have posted. */
function finalStatus(outcome: string, phase: string) {
  const dir = mkdtempSync(join(tmpdir(), 'deploy-status-'));
  dirs.push(dir);
  writeFileSync(join(dir, 'gh'), `#!/bin/bash\necho "$*" >> "${dir}/calls"\n`, { mode: 0o755 });
  chmodSync(join(dir, 'gh'), 0o755);
  const result = spawnSync('/bin/bash', ['-c', script(job('release-completion'), 'Set the final deploy status')], {
    env: {
      ...process.env,
      PATH: `${dir}:/usr/bin:/bin`,
      OUTCOME: outcome,
      PHASE: phase,
      GITHUB_REPOSITORY: 'owner/repo',
      GITHUB_SHA: 'abc123',
      STATUS_URL: 'https://example.test/run',
    },
    encoding: 'utf8',
  });
  const call = readFileSync(join(dir, 'calls'), 'utf8');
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
    ['cancelled', '', 'error', 'Superseded by a newer push; not deployed'],
    ['skipped', '', 'error', 'Superseded by a newer push; not deployed'],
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

  it('is gone from deploy.sh, which holds no GitHub token for it', () => {
    expect(deploySh).not.toContain('set_github_status');
    expect(deploySh).not.toContain('api.github.com');
    expect(deploySh).not.toMatch(/^GITHUB_TOKEN=/m);
  });
});
