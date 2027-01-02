import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import YAML from 'yaml';
import { classifyRun, hostStatus, reportOutcome } from '../../.github/scripts/deploy-outcome.mjs';

const root = resolve(import.meta.dirname, '../..');
const sha = 'a'.repeat(40);
const TRIGGER = 'Trigger VPS deploy (webhook listener)';
type Job = { name: string; conclusion: string; run_attempt?: number; steps?: { name: string; conclusion: string }[] };
const job = (name: string, conclusion: string, trigger?: string): Job => ({
  name,
  conclusion,
  run_attempt: 1,
  steps: trigger ? [{ name: TRIGGER, conclusion: trigger }] : [],
});

describe('what a finished deploy run says about its commit', () => {
  it.each([
    // Run 53205634508: the image build failed, release-completion was skipped and the commit had no deploy status.
    [
      'a failed build',
      'failure',
      false,
      [job('changes', 'success'), job('build', 'failure'), job('deploy-gate', 'failure', 'skipped')],
      { state: 'failure', description: 'Blocked: build failed; nothing shipped' },
    ],
    // Run 53222267393: only the gate says failure; a newer push cancelled the build.
    [
      'a run a newer push replaced',
      'cancelled',
      true,
      [job('build', 'cancelled'), job('deploy-gate', 'failure', 'skipped'), job('release-completion', 'cancelled')],
      { superseded: true, state: 'success', description: 'Not deployed: replaced by a newer deploy' },
    ],
    // Run 53203160312: the build had failed before the newer push cancelled the rest.
    [
      'a real failure in a cancelled run',
      'cancelled',
      true,
      [job('build', 'failure'), job('integration / integration', 'cancelled'), job('deploy-gate', 'failure')],
      { state: 'failure', description: 'Blocked: build failed; nothing shipped' },
    ],
    [
      'a run cancelled by hand',
      'cancelled',
      false,
      [job('build', 'cancelled'), job('deploy-gate', 'failure')],
      { state: 'error', description: 'Cancelled; nothing shipped' },
    ],
    [
      'a promoted release that failed before its trigger',
      'failure',
      false,
      [job('release-promoted', 'failure', 'skipped')],
      { state: 'failure', description: 'Blocked: release-promoted failed; nothing shipped' },
    ],
    [
      'a run that never started a job',
      'startup_failure',
      false,
      [],
      { state: 'failure', description: 'Blocked: the deploy run ended startup_failure; nothing shipped' },
    ],
    [
      'a docs-only push',
      'success',
      false,
      [job('build', 'skipped'), job('deploy-gate', 'success', 'skipped')],
      { state: 'success', description: 'Nothing to deploy: no image change' },
    ],
  ])('%s', (_name, conclusion, newer, jobs, expected) => {
    expect(classifyRun({ id: 7, conclusion }, jobs, newer)).toEqual(expected);
  });

  it('asks the host whenever the trigger was sent, under the attempt that sent it', () => {
    for (const sent of ['success', 'failure', 'cancelled']) {
      const jobs = [{ ...job('release-promoted', sent, sent), run_attempt: 2 }, job('release-completion', 'cancelled')];
      expect(classifyRun({ id: 7, conclusion: 'cancelled' }, jobs, true)).toEqual({ release: 'release-7-2' });
    }
  });

  it('leaves a release alone that release-completion already saw to its end', () => {
    const jobs = [job('deploy-gate', 'success', 'success'), job('release-completion', 'success')];
    expect(classifyRun({ id: 7, conclusion: 'success' }, jobs, false)).toEqual({ done: true });
    // A cache job that failed after the release does not make the deploy a failure.
    jobs.push(job('cache-maintenance / reusable-stages', 'failure'));
    expect(classifyRun({ id: 7, conclusion: 'failure' }, jobs, false)).toEqual({ done: true });
  });

  it.each([
    ['success', 'passed', 'success', 'Deployed'],
    ['superseded', undefined, 'success', 'Skipped: a newer release was already live'],
    ['rolledback', undefined, 'failure', 'Rolled back to the previous release'],
    ['fail', undefined, 'failure', 'Deploy failed on the host'],
    ['bake-rolledback', undefined, 'failure', 'Rolled back during the bake, after validation'],
    ['bake-rollback-failed', undefined, 'failure', 'Bake failed after validation; rollback failed'],
  ])('host phase %s', (phase, bake, state, description) => {
    expect(hostStatus({ phase, bake })).toEqual({ state, description });
  });
});

describe('posting it', () => {
  /** reportOutcome against a fake GitHub and a fake host; returns the statuses it posted. */
  async function report(
    jobs: Job[],
    {
      conclusion = 'failure',
      newer = false,
      current,
      host,
    }: {
      conclusion?: string;
      newer?: boolean;
      current?: { state: string; description?: string; run: number };
      host?: unknown[];
    } = {},
  ) {
    const posted: { state: string; description: string; target_url: string; context: string }[] = [];
    const answers = [...(host ?? [])];
    await reportOutcome({
      run: { id: 7, conclusion, head_sha: sha, run_number: 70, html_url: 'https://github.test/o/r/actions/runs/7' },
      github: async (path: string, body?: unknown) => {
        if (body) {
          expect(path).toBe(`statuses/${sha}`);
          posted.push(body as (typeof posted)[number]);
          return {};
        }
        if (path.startsWith('actions/runs/7/jobs')) return { jobs };
        if (path.startsWith('actions/workflows/deploy.yml/runs'))
          return { workflow_runs: [{ run_number: 70 }, ...(newer ? [{ run_number: 71 }] : [])] };
        if (path.startsWith(`commits/${sha}/statuses`))
          return current
            ? [
                { context: 'ci/other', state: 'success' },
                {
                  context: 'deploy/production',
                  ...current,
                  target_url: `https://github.test/o/r/actions/runs/${current.run}`,
                },
              ]
            : [];
        throw new Error(`unexpected ${path}`);
      },
      request: async () => {
        const state = answers.length > 1 ? answers.shift() : answers[0];
        if (state === 'unreachable') throw new Error('fetch failed');
        return state ? { status: 200, text: JSON.stringify(state) } : { status: 404, text: 'Not found' };
      },
      wait: { pollMs: 1, timeoutMs: 200, unknownMs: 20 },
      log: () => {},
    });
    return posted;
  }

  it('posts a blocked deploy on the commit, linked to its run', async () => {
    expect(await report([job('build', 'failure')])).toEqual([
      {
        state: 'failure',
        context: 'deploy/production',
        description: 'Blocked: build failed; nothing shipped',
        target_url: 'https://github.test/o/r/actions/runs/7',
      },
    ]);
  });

  it('follows the host to a failure after a newer push cancelled the run', async () => {
    const posted = await report(
      [job('release-promoted', 'success', 'success'), job('release-completion', 'cancelled')],
      { conclusion: 'cancelled', newer: true, host: [{ phase: 'swap' }, { phase: 'health' }, { phase: 'fail' }] },
    );
    expect(posted).toMatchObject([{ state: 'failure', description: 'Deploy failed on the host' }]);
  });

  it('waits for the bake, and reports a rollback in it', async () => {
    const posted = await report(
      [job('release-promoted', 'success', 'success'), job('release-completion', 'cancelled')],
      {
        conclusion: 'cancelled',
        host: [{ phase: 'success', bake: 'running' }, { phase: 'success', bake: 'running' }, { phase: 'bake-rolledback' }],
      },
    );
    expect(posted).toMatchObject([{ state: 'failure', description: 'Rolled back during the bake, after validation' }]);
  });

  it('says so when the host never took the release, or never ended it', async () => {
    const jobs = [job('deploy-gate', 'failure', 'failure')];
    expect(await report(jobs)).toMatchObject([{ state: 'failure', description: 'The VPS did not take the release' }]);
    expect(await report(jobs, { host: [{ phase: 'queued' }] })).toMatchObject([
      { state: 'error', description: 'No result from the VPS (last phase: queued)' },
    ]);
  });

  it('rides out a few lost answers, and gives up on a host that stays unreachable', async () => {
    const jobs = [job('deploy-gate', 'success', 'success')];
    expect(await report(jobs, { host: ['unreachable', 'unreachable', { phase: 'swap' }, 'unreachable', { phase: 'fail' }] })).toMatchObject([
      { state: 'failure', description: 'Deploy failed on the host' },
    ]);
    expect(await report(jobs, { host: [{ phase: 'swap' }, 'unreachable'] })).toMatchObject([
      { state: 'error', description: 'No result from the VPS (last phase: swap)' },
    ]);
  });

  it('keeps Deployed on a commit whose redeploy was only replaced, and says when one was blocked', async () => {
    const current = { state: 'success', description: 'Deployed', run: 5 };
    expect(await report([job('build', 'cancelled')], { conclusion: 'cancelled', newer: true, current })).toEqual([]);
    expect(await report([job('build', 'failure')], { current })).toMatchObject([
      { state: 'failure', description: 'Redeploy blocked: build failed; the earlier release still serves' },
    ]);
  });

  it('never overwrites a later run’s status, or repeats its own', async () => {
    expect(await report([job('build', 'failure')], { current: { state: 'pending', run: 9 } })).toEqual([]);
    const same = { state: 'failure', description: 'Blocked: build failed; nothing shipped', run: 7 };
    expect(await report([job('build', 'failure')], { current: same })).toEqual([]);
  });

  it('clips a description to GitHub’s 140 characters', async () => {
    const [posted] = await report([job('x'.repeat(200), 'failure')]);
    expect(posted!.description.length).toBeLessThanOrEqual(140);
  });
});

describe('the workflow', () => {
  const read = (file: string) => YAML.parse(readFileSync(join(root, file), 'utf8'));
  const outcome = read('.github/workflows/deploy-outcome.yml');
  const deploy = read('.github/workflows/deploy.yml');

  it('runs after every deploy run on main, whatever its conclusion, and is never cancelled', () => {
    expect(outcome.on).toEqual({ workflow_run: { workflows: ['deploy'], types: ['completed'], branches: ['main'] } });
    expect(deploy.name).toBe('deploy');
    expect(outcome.concurrency).toBeUndefined();
    expect(outcome.jobs.report.if).toBe("vars.DEPLOY_WAIT_FOR_RELEASE != 'false'");
    expect(outcome.jobs.report.permissions).toEqual({ actions: 'read', contents: 'read', statuses: 'write' });
  });

  it('reads the names deploy.yml uses', () => {
    for (const name of ['deploy-gate', 'release-promoted'])
      expect(deploy.jobs[name].steps.map((s: { name?: string }) => s.name)).toContain(TRIGGER);
    for (const name of ['release-completion', 'cache-maintenance']) expect(deploy.jobs[name]).toBeDefined();
  });
});

describe('blocked, or only replaced', () => {
  /** blocked-or-superseded.sh in run number 70, with `newest` the newest deploy run GitHub lists. */
  function verdict(results: string[], newest: string) {
    const dir = mkdtempSync(join(tmpdir(), 'superseded-'));
    dirs.push(dir);
    writeFileSync(join(dir, 'gh'), newest ? `#!/bin/bash\necho ${newest}\n` : '#!/bin/bash\nexit 1\n', { mode: 0o755 });
    return spawnSync('bash', [join(root, '.github/scripts/blocked-or-superseded.sh'), ...results], {
      env: { PATH: `${dir}:${process.env.PATH}`, GITHUB_REPOSITORY: 'o/r', GITHUB_RUN_NUMBER: '70' },
      encoding: 'utf8',
    }).stdout.trim();
  }
  it.each([
    [['success', 'cancelled'], '71', 'superseded'],
    [['success', 'cancelled', 'skipped'], '71', 'superseded'],
    [['failure', 'cancelled'], '71', 'fail'],
    [['success', 'skipped'], '71', 'fail'],
    [['success', 'cancelled'], '70', 'fail'],
    [['success', 'cancelled'], '', 'fail'],
  ])('%j with run %s newest is %s', (results, newest, state) => {
    expect(verdict(results, newest)).toBe(state);
  });

  it('decides in both release jobs, and neither a red card nor a release follows a replaced run', () => {
    const jobs = YAML.parse(readFileSync(join(root, '.github/workflows/deploy.yml'), 'utf8')).jobs;
    for (const name of ['deploy-gate', 'release-promoted']) {
      const steps = jobs[name].steps as { name?: string; id?: string; if?: string; run?: string; env?: Record<string, string> }[];
      const decide = steps.find((step) => step.id === 'decide')!;
      expect(decide.run).toContain('blocked-or-superseded.sh');
      expect(decide.env?.GH_TOKEN).toBe('${{ github.token }}');
      expect(steps.find((step) => step.name?.startsWith('Gate failed'))!.if).toContain("steps.decide.outputs.state == 'fail'");
    }
  });
});

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

describe('one Discord card per commit', () => {
  /** discord-notify.sh `card` with a fake curl (Discord) and gh (the commit's check runs and annotations). */
  function card({ event = 'workflow_dispatch', attempt = '1', earlier = '', patch = '200' } = {}) {
    const dir = mkdtempSync(join(tmpdir(), 'discord-card-'));
    dirs.push(dir);
    writeFileSync(
      join(dir, 'curl'),
      `#!/bin/bash
echo "curl $*" >> "${dir}/calls"
case "$*" in *PATCH*) printf '%s' '${patch}' ;; *) printf '{"id":"222222"}' ;; esac
`,
      { mode: 0o755 },
    );
    writeFileSync(
      join(dir, 'gh'),
      `#!/bin/bash
echo "gh $*" >> "${dir}/calls"
filter="\${@: -1}"
case "$*" in
  *check_name=build*) echo '{"check_runs":[{"id":11,"output":{"annotations_count":2}},{"id":12,"output":{"annotations_count":0}}]}' | jq -r "$filter" ;;
  *check-runs/11/annotations*) echo '[{"title":"Other","message":"1"},{"title":"Discord card","message":"${earlier}"}]' | jq -r "$filter" ;;
  *) echo '{"check_runs":[]}' | jq -r "$filter" ;;
esac
`,
      { mode: 0o755 },
    );
    writeFileSync(join(dir, 'env'), '');
    const result = spawnSync('bash', [join(root, '.github/scripts/discord-notify.sh'), 'card', '1', 't', 'd', 'f'], {
      env: {
        PATH: `${dir}:${process.env.PATH}`,
        DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
        GH_TOKEN: 't',
        GITHUB_ENV: join(dir, 'env'),
        GITHUB_REPOSITORY: 'o/r',
        GITHUB_SHA: sha,
        GITHUB_EVENT_NAME: event,
        GITHUB_RUN_ATTEMPT: attempt,
      },
      encoding: 'utf8',
    });
    expect(result.status).toBe(0);
    return { out: result.stdout, env: readFileSync(join(dir, 'env'), 'utf8'), calls: readFileSync(join(dir, 'calls'), 'utf8') };
  }

  it('edits the card the commit’s earlier deploy posted, without its old log', () => {
    const { out, env, calls } = card({ earlier: '111111' });
    expect(env).toBe('DISCORD_MSG_ID=111111\n');
    expect(calls).toContain('-X PATCH https://discord.test/hook/messages/111111');
    expect(calls).toContain('"attachments":[]');
    expect(calls).not.toContain('-X POST');
    // Left for the next deploy of the commit to find.
    expect(out).toContain('::notice title=Discord card::111111');
  });

  it.each([
    ['the first deploy of a push, without asking GitHub', { event: 'push' }],
    ['a commit with no card yet', {}],
    ['a card that was deleted', { earlier: '111111', patch: '404' }],
  ])('posts a new card for %s', (name, options) => {
    const { out, env, calls } = card(options);
    expect(env).toBe('DISCORD_MSG_ID=222222\n');
    expect(calls).toContain('-X POST');
    expect(out).toContain('::notice title=Discord card::222222');
    if (name.startsWith('the first')) expect(calls).not.toContain('gh ');
  });

  it('looks again when a push’s run is re-run', () => {
    expect(card({ event: 'push', attempt: '2', earlier: '111111' }).env).toBe('DISCORD_MSG_ID=111111\n');
  });

  it('is how every job of deploy.yml opens its card, with the token that can read the earlier one', () => {
    const jobs = YAML.parse(readFileSync(join(root, '.github/workflows/deploy.yml'), 'utf8')).jobs;
    for (const name of ['build', 'release-promoted', 'deploy-gate']) {
      const open = jobs[name].steps.filter((s: { run?: string }) => s.run?.includes('discord-notify.sh card'));
      expect(open, name).toHaveLength(1);
      expect(open[0].env.GH_TOKEN, name).toBe('${{ github.token }}');
      expect(jobs[name].permissions.checks, name).toBe('read');
    }
  });
});
