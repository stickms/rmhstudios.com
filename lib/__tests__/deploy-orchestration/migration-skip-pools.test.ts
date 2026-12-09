import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { recordRelease, readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, shaC, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Skipping the migration check, and sizing the database pools in
// the live web container.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  describe('skipping the migration check when no migration changed', () => {
    const reached = 'db-budget: max_connections=200 (usable 197), fleet peak at configured pools=150';
    const ran = (docker: string) => docker.includes('migrate deploy');

    it('skips migrate deploy when prisma/migrations is unchanged and the pool sizing reached the DB', () => {
      const { result, docker, stateDir } = fixture({ MOCK_MIGRATIONS_DIFF: '0', MOCK_DB_BUDGET: reached });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'Skipping prisma migrate deploy: nothing under prisma/migrations changed since the last successful release',
      );
      expect(ran(docker)).toBe(false);
      expect(docker).not.toContain('migrate deploy');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);

    it('runs the full check after all when the pool sizing could not reach the database, before any service starts', () => {
      const { result, docker } = fixture({ MOCK_MIGRATIONS_DIFF: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('did not reach the database; running the full migration check after all');
      expect(docker.indexOf('db-connection-budget')).toBeLessThan(docker.indexOf('migrate deploy'));
      expect(docker.indexOf('migrate deploy')).toBeLessThan(docker.indexOf(' up -d '));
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

  // Step 3b used to start a throwaway container from the new image just to read max_connections: 33-36 s mid-deploy.
  describe('sizing the DB pools in the live web container', () => {
    const reached = 'db-budget: max_connections=100 (usable 97), fleet peak at configured pools=171';
    const shrink = `${reached}\ndb-budget: DATABASE_POOL_SIZE 20 -> 9\nPOOL:DATABASE_POOL_SIZE=9`;
    const live = 'true 2099-01-01T00:00:00.123456789Z';
    const throwaway = (docker: string) =>
      docker.includes('run --rm --no-deps -T web node scripts/db-connection-budget.mjs');
    const exec = (docker: string) => docker.split('\n').find((l) => l.startsWith('exec -i ')) ?? '';

    it('asks the live container during the pull, with this release’s script and compose’s pool variables', () => {
      const { dir, result, docker } = fixture(
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: shrink, MOCK_MIGRATIONS_DIFF: '0' },
        { env: 'DATABASE_POOL_SIZE=20\nWEB_WORKERS=3\nAUTH_DB_POOL_SIZE=2\n' },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(throwaway(docker)).toBe(false);
      const line = exec(docker);
      expect(line).toContain('-w /app');
      expect(line).toContain(
        '-e DATABASE_POOL_SIZE=20 -e NITRO_CLUSTER_WORKERS=3 -e SERVER_DB_POOL_SIZE= -e AUTH_DB_POOL_SIZE=2',
      );
      expect(line).toMatch(/ rmhstudios-prod-web-blue node --input-type=module -$/);
      // Started with the pull, answered before the services start; its shrunk pool reaches the bring-up.
      expect(result.stdout.indexOf('Asking the live web container rmhstudios-prod-web-blue')).toBeLessThan(
        result.stdout.indexOf('Pulling images from GHCR'),
      );
      expect(docker.indexOf('exec -i ')).toBeLessThan(docker.indexOf(' up -d '));
      expect(readFileSync(join(dir, 'live-budget-script'), 'utf8')).toBe(
        readFileSync(resolve('scripts/db-connection-budget.mjs'), 'utf8'),
      );
      expect(readFileSync(join(dir, 'up-pool'), 'utf8').trim()).toBe('9');
      // It also proves the database reachable, so the skipped migration check stays skipped.
      expect(docker).not.toContain('migrate deploy');
      expect(result.stdout).toContain('The live web container rmhstudios-prod-web-blue answered in');
    }, 25_000);

    it('asks the green container when Apache routes to the green port', () => {
      const { result, docker } = fixture(
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: reached },
        { beforeRun: (dir) => writeFileSync(join(dir, 'active.conf'), 'Define WEB_UPSTREAM_PORT 7015\n') },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(exec(docker)).toContain(' rmhstudios-prod-web-green node');
    }, 25_000);

    it.each([
      ['there is no live container', {}, 'no running live web container (rmhstudios-prod-web-blue)'],
      [
        'the env file changed after it was created',
        { MOCK_LIVE_WEB: 'true 2000-01-01T00:00:00Z' },
        '.env.production changed after rmhstudios-prod-web-blue was created',
      ],
      [
        'its DATABASE_URL is not the env file\u2019s (an env edit, then a restart that kept the old environment)',
        {
          MOCK_LIVE_WEB: live,
          MOCK_LIVE_BUDGET: reached,
          MOCK_LIVE_ENV: 'DATABASE_URL=postgresql://old:secret@olddb:5432/rmh',
        },
        'rmhstudios-prod-web-blue holds database settings that differ from .env.production',
      ],
      [
        'it still has a DATABASE_DIRECT_URL the env file dropped',
        {
          MOCK_LIVE_WEB: live,
          MOCK_LIVE_BUDGET: reached,
          MOCK_LIVE_ENV:
            'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\nDATABASE_DIRECT_URL=postgresql://old:secret@olddb:5432/rmh',
        },
        'holds database settings that differ',
      ],
      [
        'the exec fails',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_EXIT: '1', MOCK_LIVE_BUDGET: reached },
        'did not answer usably (exit 1',
      ],
      [
        'it could not read the server',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: 'db-budget: WARNING could not read max_connections (x)' },
        'did not answer usably (exit 0',
      ],
      [
        'it is turned off',
        { MOCK_LIVE_WEB: live, MOCK_LIVE_BUDGET: reached, DEPLOY_POOL_PLAN_LIVE: '0' },
        'DEPLOY_POOL_PLAN_LIVE=0',
      ],
    ])(
      'falls back to a throwaway container when %s',
      (_why, extra: Record<string, string>, reason) => {
        const { result, docker } = fixture({ ...extra, MOCK_DB_BUDGET: reached, MOCK_MIGRATIONS_DIFF: '0' });
        expect(result.status, result.stdout + result.stderr).toBe(0);
        const line = result.stdout
          .split('\n')
          .find((l) => l.includes('Asking a throwaway container from the new image: '));
        expect(line).toContain(reason);
        expect(throwaway(docker)).toBe(true);
        // The throwaway container's answer is the reachability proof, as before.
        expect(docker).not.toContain('migrate deploy');
        // The database settings it compared are never printed.
        expect(result.stdout).not.toContain('secret');
      },
      25_000,
    );

    // A container's environment, networks and extra hosts are fixed when it is created by the web service of
    // docker-compose.yml (hotswap-web.sh's `compose run`): a release that changes either file gets the throwaway
    // container from the new image and the new compose file, which is then the reachability proof.
    it.each(['docker-compose.yml', 'deploy/hotswap-web.sh'])(
      'falls back to a throwaway container when %s changed after the live container was created',
      (file) => {
        const created = new Date('2020-01-01T00:00:00Z');
        const older = new Date('2019-01-01T00:00:00Z');
        const { result, docker } = fixture(
          {
            MOCK_LIVE_WEB: `true ${created.toISOString()}`,
            MOCK_LIVE_BUDGET: reached,
            MOCK_DB_BUDGET: reached,
            MOCK_MIGRATIONS_DIFF: '0',
          },
          {
            beforeRun: (dir) => {
              for (const f of ['.env.production', 'docker-compose.yml', 'deploy/hotswap-web.sh'])
                if (f !== file) utimesSync(join(dir, f), older, older);
            },
          },
        );
        expect(result.status, result.stdout + result.stderr).toBe(0);
        expect(result.stdout).toContain(`${file} changed after rmhstudios-prod-web-blue was created`);
        expect(throwaway(docker)).toBe(true);
        expect(exec(docker)).toBe('');
      },
      25_000,
    );

    it('asks a live container created after every file it depends on, whenever it last started', () => {
      const created = new Date('2020-01-01T00:00:00Z');
      const older = new Date('2019-01-01T00:00:00Z');
      const { result, docker } = fixture(
        { MOCK_LIVE_WEB: `true ${created.toISOString()}`, MOCK_LIVE_BUDGET: reached, MOCK_MIGRATIONS_DIFF: '0' },
        {
          beforeRun: (dir) => {
            for (const f of ['.env.production', 'docker-compose.yml', 'deploy/hotswap-web.sh'])
              utimesSync(join(dir, f), older, older);
          },
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(throwaway(docker)).toBe(false);
      expect(exec(docker)).toContain('rmhstudios-prod-web-blue');
    }, 25_000);
  });
});
