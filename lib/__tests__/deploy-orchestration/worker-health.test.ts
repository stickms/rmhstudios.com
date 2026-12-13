import { afterEach, describe, expect, it } from 'vitest';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Worker health after the swap: the second look and tolerated
// restarts.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  it('rolls back a worker that is still crash-looping after the second look', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      MOCK_LATE_GROWS: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('watching 1s more before deciding on a rollback');
    expect(result.stdout).toContain('Still failing after the second look');
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaA);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  // A worker that restarted twice and then settled is a busy host, not a bad release: the first wave fails it,
  // the second look (a fresh baseline, then a quiet window) forgives it, and nothing is rolled back.
  it('forgives a worker that flapped and then settled: no rollback after the second look', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('health checks failed for:');
    expect(result.stdout).toContain('Recovered:');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // The 2026-12-10 and 2026-12-13 rollbacks: a worker restarting while the fleet boots is not a failed release. The
  // check waits (within the deadline) for each worker to run steadily for the settle window, however many restarts it
  // took to get there; it used to fail any worker that restarted twice in a fixed window after `compose up`.
  it('passes the first wave when a worker restarts while booting and then settles, within the deadline', () => {
    const { result, stateDir } = fixture({ MOCK_FLAP_UNTIL: '6', HEALTH_RECHECK_SECONDS: '1' });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(result.stdout + result.stderr).toMatch(/health: jobs settled after \d+ change\(s\)/);
    expect(result.stdout).not.toContain('health checks failed for:');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // The second look used to start after the bake and add its 90 s to the release. It now starts as soon as the first
  // wave fails, in the background job, and is over before the bake ends; after the bake only the re-probe runs.
  it('gives a first wave that failed its second look during the bake, and forgives what settled', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_FLAP_FIRST_WAVE: '1',
      MOCK_BAKE_UNTIL_SECOND_LOOK: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(existsSync(join(dir, 'second-look-in-bake'))).toBe(true);
    expect(result.stdout).toContain('watching 1s more, during the web bake, before deciding on a rollback');
    // Why each worker failed the first wave: what it was first and last seen as.
    expect(result.stdout + result.stderr).toMatch(
      /health: jobs failed: not running steadily for 0s within 2s \(first 'fixture-work true \d+', now 'fixture-work true \d+', \d+ change\(s\)\)/,
    );
    expect(result.stdout).toContain('Recovered: jobs ladder-worker medschools-worker answered the second look');
    // No second look of its own after the bake.
    expect(result.stdout).not.toContain('watching 1s more before deciding');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    const steps = (readState(stateDir, 'release-candidate')?.steps ?? []).map((s: { name: string }) => s.name);
    expect(steps).toEqual(
      expect.arrayContaining(['health-first-wave', 'first-wave-failed-jobs', 'health-second-look', 'health-join']),
    );
    expect(steps).not.toContain('second-look-failed-jobs');
  }, 25_000);
  it('rolls back after the bake, without looking again, when the second look during the bake still fails', () => {
    const { result, stateDir } = fixture({
      MOCK_FLAP_UNTIL: '1000',
      MOCK_BAKE_UNTIL_SECOND_LOOK: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Still failing after the second look: jobs ladder-worker medschools-worker');
    expect(result.stdout).not.toContain('watching 1s more before deciding');
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
    // The failing services are in the journal, where CI (release-status) can read them.
    const steps = (readState(stateDir, 'release-candidate')?.steps ?? []).map((s: { name: string }) => s.name);
    expect(steps).toEqual(
      expect.arrayContaining(['first-wave-failed-jobs', 'second-look-failed-medschools-worker', 'unhealthy-ladder-worker']),
    );
  }, 25_000);
  it('HEALTH_RECHECK_SECONDS=0 rolls back on the first failed wave, as before', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '2',
      HEALTH_RECHECK_SECONDS: '0',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  it('tolerates ONE worker restart that left it running: warns, does not roll back', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(result.stdout + result.stderr).toContain('restarted 1x during the deploy window');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  it('WORKER_RESTARTS_TOLERATED=0 restores the strict rule: one restart rolls back', () => {
    const { result, stateDir } = fixture({
      MOCK_LATE_FAILURE: '1',
      MOCK_LATE_RESTARTS: '1',
      WORKER_RESTARTS_TOLERATED: '0',
      HEALTH_RECHECK_SECONDS: '0',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(result.stdout).toContain('Rolling back non-web services');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
});
