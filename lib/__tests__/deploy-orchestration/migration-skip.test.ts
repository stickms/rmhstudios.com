import { afterEach, describe, expect, it } from 'vitest';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { recordRelease, readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, shaC, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Skipping the migration check when no migration changed.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  describe('skipping the migration check when no migration changed', () => {
    const reached = 'db-budget: max_connections=200 (usable 197), fleet peak at configured pools=150';
    const ran = (docker: string) => docker.includes('scripts/db/migrate.mjs');

    it('skips the migration when drizzle/ is unchanged and the pool sizing reached the DB', () => {
      const { result, docker, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'Skipping the migration check: nothing under drizzle/ changed since the last successful release',
      );
      expect(ran(docker)).toBe(false);
      expect(docker).not.toContain('scripts/db/migrate.mjs');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);

    it('runs the full check after all when the pool sizing could not reach the database, before any service starts', () => {
      const { result, docker } = fixture({ MOCK_MIGRATIONS_DIFF: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('did not reach the database; running the full migration check after all');
      expect(docker.indexOf('db-connection-budget')).toBeLessThan(docker.indexOf('scripts/db/migrate.mjs'));
      expect(docker.indexOf('scripts/db/migrate.mjs')).toBeLessThan(docker.indexOf(' up -d '));
    }, 25_000);

    it('fails the release, unchanged, when that late check finds the migration state broken', () => {
      const { dir, result, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_MIGRATION_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
      expect(existsSync(join(dir, 'swaps'))).toBe(false);
    }, 25_000);

    it('runs the check when migrations changed, or on DEPLOY_FORCE_MIGRATE_CHECK=1', () => {
      expect(ran(fixture({ MOCK_DB_BUDGET: reached }).docker)).toBe(true);
      const forced = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached, DEPLOY_FORCE_MIGRATE_CHECK: '1' });
      expect(forced.result.stdout).toContain('Running the migration check: DEPLOY_FORCE_MIGRATE_CHECK=1');
      expect(ran(forced.docker)).toBe(true);
    }, 40_000);

    it('runs the check when a later release reached the migrate stage and failed', () => {
      const { result, docker } = fixture(
        { MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached },
        {
          beforeRun: (_dir, stateDir) => {
            for (const phase of ['queued', 'lock-acquired', 'migrate', 'fail'])
              recordRelease(stateDir, 'release-broken', shaC, phase);
          },
        },
      );
      expect(result.stdout).toContain('(release-broken fail) is not the last successful one');
      expect(ran(docker)).toBe(true);
    }, 25_000);
  });
});
