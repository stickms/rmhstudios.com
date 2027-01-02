import { afterEach, describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import YAML from 'yaml';

/**
 * New English strings are translated without anyone starting it (docs/translations.md): on the pull request
 * (ci-pr-catalogs.test.ts), and after the deploy of its merge this workflow commits them and ships what is missing.
 */
const workflow = YAML.parse(readFileSync('.github/workflows/i18n-translate.yml', 'utf8'));
const deploy = YAML.parse(readFileSync('.github/workflows/deploy.yml', 'utf8'));
const steps: { name?: string; id?: string; if?: string; run?: string }[] = workflow.jobs.translate.steps;
const redeploy = steps.find((step) => step.name === 'Redeploy main')!;

let dir = '';
afterEach(() => dir && rmSync(dir, { recursive: true, force: true }));

/** Runs the redeploy step with a `gh` that answers `busy` in turn, and gives back what it was asked. */
function runRedeploy(busy: string[]): string[] {
  dir = mkdtempSync(join(tmpdir(), 'rmh-i18n-'));
  writeFileSync(join(dir, 'answers'), `${busy.join('\n')}\n`);
  writeFileSync(
    join(dir, 'gh'),
    `#!/bin/bash
cd "${dir}"
echo "$1 $2 $3" >> asked
if [ "$1" = run ]; then
  answer=$(head -1 answers); sed -i 1d answers
  [ "$answer" = fail ] && exit 1
  echo "$answer"
fi
`,
  );
  chmodSync(join(dir, 'gh'), 0o755);
  execFileSync('bash', ['-e', '-c', redeploy.run!], {
    env: {
      ...process.env,
      PATH: `${dir}:${process.env.PATH}`,
      DEPLOY_POLL_SECONDS: '0',
      GITHUB_STEP_SUMMARY: join(dir, 'summary'),
    },
  });
  return readFileSync(join(dir, 'asked'), 'utf8').trim().split('\n');
}

describe('the translate workflow', () => {
  it('starts when a deploy of main ends, not beside it: a commit to i18n/catalogs meanwhile stops its promotion', () => {
    expect(workflow.on.workflow_run).toEqual({ workflows: [deploy.name], types: ['completed'], branches: ['main'] });
    expect(workflow.on.push).toBeUndefined();
    expect(workflow.on.pull_request).toBeUndefined();
    expect(workflow.jobs.translate.if).toContain("github.event.workflow_run.conclusion != 'cancelled'");
  });

  it('does nothing unless the strings changed since the last run that finished', () => {
    const due = steps.find((step) => step.id === 'due')!;
    expect(due.run).toContain('pr-catalogs.mjs due --base "$TRANSLATED"');
    for (const name of ['Pull the catalogs', 'Fetch what the pull requests paid for', 'Translate'])
      expect(steps.find((step) => step.name === name)!.if).toContain("steps.due.outputs.due == 'true'");
    const remember = steps.find((step) => step.name === 'Remember what is translated')!;
    // Not after a run for some locales only, and not after one that failed (no status function: success() is implied).
    expect(remember.if).toContain('!inputs.locales');
    expect(remember.if).not.toMatch(/always|cancelled|failure/);
  });

  it('never cancels a run: what it has translated is paid for', () => {
    expect(workflow.concurrency['cancel-in-progress']).toBe(false);
  });

  it('takes what the pull requests paid for, and deploys again only what the live site lacks', () => {
    const translate = steps.find((step) => step.id === 'translate') as { env: Record<string, string> };
    expect(translate.env.I18N_REUSE_DIR).toBe('${{ steps.paid.outputs.dirs }}');
    expect(redeploy.if).toContain("github.event_name == 'workflow_run' || inputs.deploy");
    expect(redeploy.if).toContain("steps.live.outputs.live != 'true'");
    // A failed deploy says nothing about what is live.
    expect(steps.find((step) => step.id === 'live')!.if).toContain("workflow_run.conclusion == 'success'");
  });

  it('lets the running deploy finish, since a new one would cancel it', () => {
    expect(deploy.concurrency['cancel-in-progress']).toBe(true);
    expect(runRedeploy(['2', 'fail', '1', '0'])).toEqual([
      'run list --workflow',
      'run list --workflow',
      'run list --workflow',
      'run list --workflow',
      'workflow run deploy.yml',
    ]);
  });
});
