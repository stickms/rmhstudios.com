/**
 * RmhTube — Standalone Server database client
 * Delegates to the shared factory for consistent pool configuration.
 */
import { createServerDb, disconnectDb as _disconnect } from '../shared/db-client';
import { logger } from './logger';

let dbInstance: ReturnType<typeof createServerDb> | null = null;

export function getDb() {
  if (!dbInstance) {
    dbInstance = createServerDb(logger);
  }
  return dbInstance;
}

export async function disconnectDb(): Promise<void> {
  if (dbInstance) {
    await _disconnect(dbInstance, logger);
    dbInstance = null;
  }
}
