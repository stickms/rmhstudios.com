import { describe, it, expect, vi, afterEach } from 'vitest';

/**
 * The production build bundles lib/db.server.ts twice (Nitro + _ssr). Each
 * copy must reuse the one client and pool rather than open a second pool.
 */
describe('db.server is a per-process singleton across bundled copies', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    const g = globalThis as {
      db?: unknown;
      dbRead?: unknown;
    };
    delete g.db;
    delete g.dbRead;
  });

  it('a second evaluation of the module in production reuses the client', async () => {
    vi.stubEnv('NODE_ENV', 'production');
    vi.stubEnv('DATABASE_URL', 'postgresql://u:p@127.0.0.1:1/none');
    vi.stubEnv('DATABASE_REPLICA_URL', '');
    vi.resetModules();
    const first = await import('@/lib/db.server');
    vi.resetModules(); // a second bundled copy of the same module
    const second = await import('@/lib/db.server');
    expect(second).not.toBe(first);
    expect(second.db).toBe(first.db);
    expect(second.dbRead).toBe(first.dbRead);
  });
});
