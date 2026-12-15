import { afterEach, describe, expect, it } from 'vitest';
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, fixture, shaA } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts): the patch notes (scripts/gen-patch-notes.mjs) are written
// after the release is recorded as a success, in the live web container, and nothing they do changes the result.
afterEach(cleanup);

const withScript = (dir: string) => {
  mkdirSync(join(dir, 'scripts'), { recursive: true });
  copyFileSync(resolve('scripts/gen-patch-notes.mjs'), join(dir, 'scripts/gen-patch-notes.mjs'));
};
const execLine = (docker: string) => docker.split('\n').find((l) => l.includes('PATCH_NOTES_COMMITS=')) ?? '';

describe('patch notes after validation', () => {
  it('pipes the release copy of the script into the live web container, after the success is recorded', () => {
    const { dir, result, docker, stateDir } = fixture({}, { beforeRun: withScript });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
    const line = execLine(docker);
    expect(line).toMatch(/^exec -i -w \/app -e PATCH_NOTES_COMMITS=\S+ -e PATCH_NOTES_ADDED=\S* \S+-web-blue node --input-type=module -$/);
    expect(readFileSync(join(dir, 'live-budget-script'), 'utf8')).toBe(readFileSync('scripts/gen-patch-notes.mjs', 'utf8'));
    const success = result.stdout.indexOf('recorded as a success');
    expect(success).toBeGreaterThan(0);
    expect(success).toBeLessThan(result.stdout.indexOf('Writing patch notes'));
  }, 25_000);

  it('never changes the result when the step fails', () => {
    const { result, stateDir } = fixture({ MOCK_LIVE_EXIT: '1', MOCK_LIVE_BUDGET: 'boom' }, { beforeRun: withScript });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
    expect(result.stdout).toContain('the patch notes step ended with exit 1');
  }, 25_000);

  it('can be turned off, and is skipped when the checkout has no script', () => {
    const off = fixture({ DEPLOY_PATCH_NOTES: '0' }, { beforeRun: withScript });
    expect(off.result.status).toBe(0);
    expect(off.result.stdout).toContain('DEPLOY_PATCH_NOTES=0');
    expect(execLine(off.docker)).toBe('');
    const none = fixture();
    expect(none.result.status).toBe(0);
    expect(execLine(none.docker)).toBe('');
    expect(existsSync(join(none.dir, 'scripts/gen-patch-notes.mjs'))).toBe(false);
  }, 40_000);

  it('gives way to a rollback already waiting for the lock', () => {
    const waiter = spawn('sleep', ['30']);
    try {
      const { result, docker } = fixture(
        { MOCK_NEWER_QUEUED: `${waiter.pid}\n${shaA}\nrollback\n9999999999\n` },
        { beforeRun: withScript },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Not writing patch notes for this release');
      expect(execLine(docker)).toBe('');
    } finally {
      waiter.kill();
    }
  }, 25_000);
});
