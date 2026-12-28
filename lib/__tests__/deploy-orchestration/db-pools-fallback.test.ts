import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Sizing the database pools: when it falls back to a throwaway
// container.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // Step 3b used to start a throwaway container from the new image just to read max_connections: 33-36 s mid-deploy.
  describe('sizing the DB pools in the live web container', () => {
    const reached = 'db-budget: max_connections=100 (usable 97), fleet peak at configured pools=171';
    const live = 'true 2099-01-01T00:00:00.123456789Z';
    const throwaway = (docker: string) =>
      docker.includes('run --rm --no-deps -T web node scripts/db-connection-budget.mjs');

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
        expect(docker).not.toContain('scripts/db/migrate.mjs');
        // The database settings it compared are never printed.
        expect(result.stdout).not.toContain('secret');
      },
      25_000,
    );
  });
});
