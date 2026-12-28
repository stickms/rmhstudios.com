import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { cleanup, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Sizing the database pools in the live web container: which
// container it asks.
afterEach(cleanup);

describe('production deploy orchestration', () => {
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
      expect(docker).not.toContain('scripts/db/migrate.mjs');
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
