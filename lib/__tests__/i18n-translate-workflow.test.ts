import { afterEach, describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import YAML from 'yaml';

/**
 * New English strings are translated without anyone starting it (docs/translations.md): the workflow runs on every push
 * to main that changes them, and ships what it made without cancelling the deploy of that push.
 */
const workflow = YAML.parse(readFileSync('.github/workflows/i18n-translate.yml', 'utf8'));
const deploy = YAML.parse(readFileSync('.github/workflows/deploy.yml', 'utf8'));
const steps: { name?: string; if?: string; run?: string }[] = workflow.jobs.translate.steps;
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
  it('starts when a push to main changes the English strings, and only main', () => {
    expect(workflow.on.push.branches).toEqual(['main']);
    expect(workflow.on.push.paths).toContain('locales/en/**');
    expect(workflow.on.pull_request).toBeUndefined();
  });

  it('starts when the namespaces, the locales or the rules change', () => {
    for (const path of ['lib/i18n/config.ts', 'lib/i18n/diff.ts', 'scripts/translate-locales.ts']) {
      expect(workflow.on.push.paths).toContain(path);
      readFileSync(path);
    }
    expect(workflow.on.push.paths).toContain('lib/i18n/corrections/**');
  });

  it('never cancels a run: what it has translated is paid for', () => {
    expect(workflow.concurrency['cancel-in-progress']).toBe(false);
  });

  it('ships what a push translated: a push has no `deploy` input to say so', () => {
    expect(redeploy.if).toContain("github.event_name == 'push' || inputs.deploy");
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
