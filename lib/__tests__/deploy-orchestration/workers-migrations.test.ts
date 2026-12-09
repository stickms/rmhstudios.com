import { afterEach, describe, expect, it } from 'vitest';
import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, shaC, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Worker health after the swap, and the migration step.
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
  // The best-effort tail must never hold up a rollback: here it waits (up to 10 minutes) for a wiki stuck at
  // 'starting', and the non-web rollback asks it to stop instead of waiting that out.
  it('does not wait out the best-effort tail before rolling the non-web services back', () => {
    const started = Date.now();
    const { result, stateDir } = fixture(
      {
        MOCK_LATE_FAILURE: '1',
        MOCK_LATE_RESTARTS: '2',
        MOCK_LATE_GROWS: '1',
        HEALTH_RECHECK_SECONDS: '1',
        MOCK_WIKI_HEALTH: 'starting',
        DEPLOY_WIKI_WAIT_SECONDS: '600',
      },
      { beforeRun: (_d, s) => writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`) },
    );
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(Date.now() - started).toBeLessThan(18_000);
    expect(result.stdout).toContain('Stopping the best-effort steps (rolling the non-web services back)');
    expect(result.stdout).toContain('not waited for: rolling the non-web services back');
    expect(result.stdout.indexOf('Stopping the best-effort steps')).toBeLessThan(
      result.stdout.indexOf('Rolling back non-web services'),
    );
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  // Nor an early exit, which holds the deploy lock until cleanup ends: a bake that rolled back kills a stalled Demucs
  // model download (it used to be waited for, up to about an hour) and skips the steps after it.
  it.skipIf(process.platform === 'win32')(
    'kills a stalled Demucs download when the deploy exits early, and skips the rest of the tail',
    () => {
      const started = Date.now();
      const { dir, result } = fixture(
        {
          MOCK_BAKE_UNTIL_TAIL: '1',
          MOCK_SWAP_EXIT: '3',
          CURL_BIN: 'stalled-curl',
          DEMUCS_MODEL_DIR: 'models',
          DEMUCS_MODEL_BYTES: '10',
        },
        {
          env: 'RMX_INTERNAL_SECRET=fixture\n',
          beforeRun: (d, s) => {
            writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`);
            copyFileSync(resolve('deploy/ensure-demucs-model.sh'), join(d, 'deploy/ensure-demucs-model.sh'));
            // A download that never ends. Its start is recorded, so the hotswap can end the bake only once it runs.
            writeFileSync(
              join(d, 'bin/stalled-curl'),
              `#!/bin/bash\ntouch "$MOCK_ROOT/download-started"\nexec sleep 60\n`,
              {
                mode: 0o755,
              },
            );
            writeFileSync(
              join(d, 'deploy/hotswap-web.sh'),
              readFileSync(join(d, 'deploy/hotswap-web.sh'), 'utf8').replace(
                'echo swap >>',
                'for _ in $(seq 1 500); do [ -f "$MOCK_ROOT/download-started" ] && break; sleep 0.02; done\necho swap >>',
              ),
            );
          },
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(Date.now() - started).toBeLessThan(18_000);
      expect(existsSync(join(dir, 'download-started')), 'the download must have started').toBe(true);
      expect(result.stdout).toContain('Stopping the best-effort steps (the deploy is exiting (exit 1))');
      expect(result.stdout).toContain('Stopping the Demucs model check: the deploy is exiting');
      expect(result.stdout).toContain('the Demucs model download failed');
      expect(result.stdout).toContain('Skipped the exchange check: the deploy is exiting');
      expect(readdirSync(join(dir, 'models')).filter((f) => f.endsWith('.part'))).toEqual([]);
    },
    25_000,
  );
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
  // The second look used to start after the bake and add its 90 s to the release. It now starts as soon as the first
  // wave fails, in the background job, and is over before the bake ends; after the bake only the re-probe runs.
  it('gives a first wave that failed its second look during the bake, and forgives what settled', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_FLAP_UNTIL: '6',
      MOCK_BAKE_UNTIL_SECOND_LOOK: '1',
      HEALTH_RECHECK_SECONDS: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(existsSync(join(dir, 'second-look-in-bake'))).toBe(true);
    expect(result.stdout).toContain('watching 1s more, during the web bake, before deciding on a rollback');
    // Why each worker failed the first wave: its baseline and what it is now.
    expect(result.stdout + result.stderr).toContain("health: jobs failed: baseline 'true 1', now 'true 4'");
    expect(result.stdout).toContain('Recovered: jobs ladder-worker medschools-worker answered the second look');
    // No second look of its own after the bake.
    expect(result.stdout).not.toContain('watching 1s more before deciding');
    expect(result.stdout).not.toContain('Rolling back non-web services');
    const steps = (readState(stateDir, 'release-candidate')?.steps ?? []).map((s: { name: string }) => s.name);
    expect(steps).toEqual(expect.arrayContaining(['health-first-wave', 'health-second-look', 'health-join']));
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
  it('preserves the approved SHA through a script self-update while main advances', () => {
    const { result, stateDir, docker } = fixture({
      MOCK_SELF_UPDATE: '1',
    });
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-app:${shaB}`);
    expect(docker).not.toContain(`:${shaC}`);
  }, 25_000);
  it('does not mark a partially failed migration rolled back or move traffic', () => {
    const { dir, result, stateDir, docker } = fixture({
      MOCK_MIGRATION_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).not.toContain('resolve --rolled-back');
    expect(result.stdout).toContain('P3009');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
    // One attempt: a migration failure is never retried.
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(1);
    expect(result.stdout).toContain('ERROR: Database migration failed.');
  }, 25_000);
  // One `migrate deploy` container per attempt, never a `migrate status` first.
  it('migrates with a single migrate deploy container', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('migrate status');
    const deploys = docker.split('\n').filter((l) => l.includes('migrate deploy'));
    expect(deploys).toHaveLength(1);
    expect(deploys[0]).toContain('PGOPTIONS=-c lock_timeout=5s -c statement_timeout=0');
    expect(result.stdout).toContain('No pending migrations to apply.');
  }, 25_000);
  it('retries migrate deploy while the database cannot be reached, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_UNREACHABLE: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('Database not reachable yet, retrying in 0s... (2/10)');
  }, 25_000);
  it('fails the release as "database not reachable" when it never answers', () => {
    const { dir, result, stateDir, docker } = fixture({
      MOCK_MIGRATE_UNREACHABLE: 'always',
      MIGRATION_RETRIES: '3',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain('ERROR: Database not reachable after 3 attempts.');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
  }, 25_000);
  // A container that never started ran nothing: retried, as the old `migrate status` loop retried it, and reported
  // as what it was, never as a migration failure that sends the operator to the recovery runbook.
  it('retries a migrate deploy container that did not start, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_NOSTART: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain(
      'The migration container did not start (no output from Prisma), retrying in 0s... (1/10)',
    );
    expect(result.stdout).toContain('context deadline exceeded');
    expect(result.stdout).not.toContain('Database migration failed');
  }, 25_000);
  // Empty output is `no-prisma` too; the retry and the final report must survive it under `set -euo pipefail`.
  it('retries a migrate container killed before it printed anything, then migrates', () => {
    const { result, docker } = fixture({
      MOCK_MIGRATE_NOSTART: '2',
      MOCK_MIGRATE_SILENT: '1',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('migrate deploy'))).toHaveLength(3);
    expect(result.stdout).toContain(
      'The migration container did not start (no output from Prisma), retrying in 0s... (2/10)',
    );
  }, 25_000);
  it('reports a migrate container that never printed anything as "did not start"', () => {
    const { result, stateDir } = fixture({
      MOCK_MIGRATE_NOSTART: 'always',
      MOCK_MIGRATE_SILENT: '1',
      MIGRATION_RETRIES: '2',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(result.stdout).toContain('ERROR: The migration container did not start after 2 attempts');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
  }, 25_000);
  it('fails the release as "migration container did not start" when it never starts', () => {
    const { dir, result, stateDir } = fixture({
      MOCK_MIGRATE_NOSTART: 'always',
      MIGRATION_RETRIES: '3',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(result.stdout).toContain('ERROR: The migration container did not start after 3 attempts');
    expect(result.stdout).not.toContain('Database migration failed');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
  }, 25_000);
  it('fails closed when the approved commit cannot be fetched', () => {
    const { result, stateDir, docker } = fixture({
      MOCK_UNREACHABLE: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).not.toContain('pull ');
    expect(result.stdout).toContain('Cannot fetch the approved SHA');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
});
