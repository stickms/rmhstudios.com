import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, quote, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The release journal.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // The journal times each step, so a slow migrate or health stage can be attributed without webhook.log.
  it('journals the time of each step before the result', () => {
    const { result, stateDir } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const steps: { name: string; seconds: number }[] = readState(stateDir, 'release-candidate')?.steps ?? [];
    const names = steps.map((s) => s.name);
    for (const name of ['fetch-code', 'pull-images', 'migration-check', 'pool-sizing', 'services-up', 'health-join'])
      expect(names).toContain(name);
    for (const step of steps) expect(Number.isInteger(step.seconds)).toBe(true);
  }, 25_000);
  it("journals the host's and the containers' memory", () => {
    const { result, stateDir } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain(
      "Host memory: 8000 MB, 2000 MB available, 1000 of 4000 MB swap used; the running containers' limits add up to 2304 MB.",
    );
    expect(readState(stateDir, 'release-candidate')?.memory).toEqual({
      totalMb: 8000,
      availableMb: 2000,
      swapTotalMb: 4000,
      swapUsedMb: 1000,
      containers: [{ name: 'rmhstudios-prod-web-blue', limitMb: 2304, usedMb: 1000, anonMb: 900, peakMb: 2000 }],
    });
  }, 25_000);
  // One node start for all of them, just before the result, instead of one read-modify-write (two fsyncs) per step on
  // the path to `validated`.
  it.skipIf(process.platform === 'win32')(
    'journals every step in one write before the result',
    () => {
      const { dir, result, stateDir } = fixture(
        {},
        {
          beforeRun: (d) =>
            writeFileSync(
              join(d, 'bin/node'),
              `#!/bin/bash\nprintf '%s\\n' "$*" >> "$MOCK_ROOT/node.log"\nexec ${quote(process.execPath)} "$@"\n`,
              { mode: 0o755 },
            ),
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const calls = readFileSync(join(dir, 'node.log'), 'utf8').split('\n');
      expect(calls.filter((c) => /release-state\.mjs step /.test(c))).toEqual([]);
      expect(calls.filter((c) => /release-state\.mjs steps /.test(c))).toHaveLength(1);
      const state = readState(stateDir, 'release-candidate');
      const names = (state?.steps ?? []).map((s: { name: string }) => s.name);
      expect(names).toContain('fetch-code');
      expect(names).toContain('health-join');
      // Each step keeps the time it ended, not the time of the write.
      const at = (state?.steps ?? []).map((s: { at: number }) => s.at);
      expect(at).toEqual([...at].sort((a, b) => a - b));
      const validated = state?.events.find((e: { phase: string }) => e.phase === 'validated')?.at;
      for (const t of at) expect(t).toBeLessThanOrEqual(validated);
    },
    25_000,
  );
  it('journals the steps of a release that fails', () => {
    const { result, stateDir } = fixture({ MOCK_MIGRATION_FAIL: '1' });
    expect(result.status).not.toBe(0);
    const state = readState(stateDir, 'release-candidate');
    expect(state?.phase).toBe('fail');
    expect((state?.steps ?? []).map((s: { name: string }) => s.name)).toContain('fetch-code');
  }, 25_000);
  it('assigns a valid release identity to a manual deployment', () => {
    const { result, stateDir } = fixture({
      DEPLOY_RELEASE_ID: '',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.id).toMatch(/^release-\d+-\d+$/);
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
});
