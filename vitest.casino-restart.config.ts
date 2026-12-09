/**
 * testing/integration/casino-restart.test.ts on its own:
 *
 *   DATABASE_URL=… [INTEGRATION_REDIS_STATE_URL=redis://127.0.0.1:6379] pnpm exec vitest run --config vitest.casino-restart.config.ts
 *
 * The file runs the socket hub's casino tier inside the test process against a migrated Postgres (and Redis, when
 * INTEGRATION_REDIS_STATE_URL is set), and never reaches the web app. So it needs no running app, no global setup
 * (testing/integration/global-setup.ts waits for /api/ready and signs up users), and no image: CI runs it in the
 * `casino-restart` job of .github/workflows/ci-checks.yml, on every pull request, on main and nightly, beside the unit
 * tests, and the candidate image's integration run does not wait on it.
 */
import { workspaceAliases } from './vitest.aliases.mjs';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    environment: 'node',
    include: ['testing/integration/casino-restart.test.ts'],
    testTimeout: 30_000,
    hookTimeout: 60_000,
    pool: 'forks',
  },
  resolve: { alias: workspaceAliases },
});
