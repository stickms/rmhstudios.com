/**
 * Shared database client factory for standalone WebSocket servers.
 *
 * Each server process (socket-server, rmhbox, rmhtube) should call
 * `createServerPrismaClient()` once at startup. The factory configures
 * the pg pool with sensible pool defaults for long-running servers.
 *
 * Usage:
 *   import { createServerPrismaClient, disconnectPrisma } from '../shared/prisma-client';
 *   const prisma = createServerPrismaClient(logger);
 *   // on shutdown:
 *   await disconnectPrisma(prisma, logger);
 */

import { Pool } from 'pg';
import type { Db } from '../../lib/db';
import { type Around, createClient } from '../../lib/db/query/client';
import { canPrepare } from '../../lib/db/query/session';
import { recordQuery, setGauge } from '../../lib/perf/process-metrics';
import { guardPool } from '../../lib/perf/process-guards';
import type { Logger } from './logger';
import { envInt } from './config';

/**
 * Times every query for the hub's `/internal/metrics` (the same idea as the web
 * tier's `aroundQuery` in lib/prisma.server.ts). There is no request budget here, so
 * slow queries carry no route label. The recorder never throws and a failed query
 * is re-thrown untouched.
 */
const timeQuery: Around = async ({ model, operation }, run) => {
  const startedAt = performance.now();
  let ok = false;
  try {
    const result = await run();
    ok = true;
    return result;
  } finally {
    recordQuery({ op: `${model ?? 'raw'}.${operation}`, durationMs: performance.now() - startedAt, ok });
  }
};

export function createServerPrismaClient(logger: Logger): Db.Database {
  const connectionString = process.env.DATABASE_URL;
  if (!connectionString) {
    logger.error({ event: 'prisma_client_no_db_url', message: 'DATABASE_URL not set' });
    throw new Error('DATABASE_URL environment variable is required');
  }

  const max = envInt('SERVER_DB_POOL_SIZE', 5);
  const poolConfig = {
    connectionString,
    max,
    idleTimeoutMillis: 30_000,
    connectionTimeoutMillis: 10_000,
  };
  const pool = guardPool(new Pool(poolConfig), { pool: 'db' });
  setGauge('db.pool.total', () => pool.totalCount);
  setGauge('db.pool.idle', () => pool.idleCount);
  setGauge('db.pool.waiting', () => pool.waitingCount);
  setGauge('db.pool.max', () => max);

  logger.info({ event: 'prisma_client_created' });
  return createClient({ pool, around: timeQuery, prepare: canPrepare(connectionString) });
}

/**
 * Load the schema and open the first pool connection at boot instead of on the
 * first player's action. Fire-and-forget: a failure only means the first real
 * query pays as before.
 */
export async function warmPrismaClient(client: Db.Database, logger: Logger): Promise<void> {
  const started = Date.now();
  try {
    await client.$queryRaw`SELECT 1`;
    logger.info({ event: 'prisma_warmed', ms: Date.now() - started });
  } catch (err) {
    logger.warn({ event: 'prisma_warm_failed', error: String(err) });
  }
}

export async function disconnectPrisma(client: Db.Database, logger: Logger): Promise<void> {
  await client.$disconnect();
  logger.info({ event: 'prisma_client_disconnected' });
}
