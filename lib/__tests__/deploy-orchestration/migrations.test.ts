import { afterEach, describe, expect, it } from 'vitest';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, shaC, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The approved commit and the migration step.
afterEach(cleanup);

describe('production deploy orchestration', () => {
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
    expect(docker).not.toContain('migrate.mjs resolve');
    expect(result.stdout).toContain('Migration unsafe_migration failed');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
    // One attempt: a migration failure is never retried.
    expect(docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'))).toHaveLength(1);
    expect(result.stdout).toContain('ERROR: Database migration failed.');
  }, 25_000);
  // One container per attempt, never a status check first.
  it('migrates with a single container', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('migrate.mjs status');
    const deploys = docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'));
    expect(deploys).toHaveLength(1);
    expect(deploys[0]).toContain('PGOPTIONS=-c lock_timeout=5s -c statement_timeout=0');
    expect(result.stdout).toContain('Nothing to apply.');
  }, 25_000);
  it('retries while the database cannot be reached, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_UNREACHABLE: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'))).toHaveLength(3);
    expect(result.stdout).toContain('Database not reachable yet, retrying in 0s... (2/10)');
  }, 25_000);
  it('fails the release as "database not reachable" when it never answers', () => {
    const { dir, result, stateDir, docker } = fixture({
      MOCK_MIGRATE_UNREACHABLE: 'always',
      MIGRATION_RETRIES: '3',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status).not.toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'))).toHaveLength(3);
    expect(result.stdout).toContain('ERROR: Database not reachable after 3 attempts.');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    expect(existsSync(join(dir, 'swaps'))).toBe(false);
  }, 25_000);
  // A container that never started ran nothing: retried, as the old `migrate status` loop retried it, and reported
  // as what it was, never as a migration failure that sends the operator to the recovery runbook.
  it('retries a migration container that did not start, then migrates', () => {
    const { result, docker } = fixture({ MOCK_MIGRATE_NOSTART: '2', MIGRATION_RETRY_DELAY_SECONDS: '0' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'))).toHaveLength(3);
    expect(result.stdout).toContain(
      'The migration container did not start (no output from the migration script), retrying in 0s... (1/10)',
    );
    expect(result.stdout).toContain('context deadline exceeded');
    expect(result.stdout).not.toContain('Database migration failed');
  }, 25_000);
  // Empty output is `no-start` too; the retry and the final report must survive it under `set -euo pipefail`.
  it('retries a migrate container killed before it printed anything, then migrates', () => {
    const { result, docker } = fixture({
      MOCK_MIGRATE_NOSTART: '2',
      MOCK_MIGRATE_SILENT: '1',
      MIGRATION_RETRY_DELAY_SECONDS: '0',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker.split('\n').filter((l) => l.includes('scripts/db/migrate.mjs'))).toHaveLength(3);
    expect(result.stdout).toContain(
      'The migration container did not start (no output from the migration script), retrying in 0s... (2/10)',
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
