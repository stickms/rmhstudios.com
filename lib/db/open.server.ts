/** A database client of a script's or worker's own. The site's is lib/db.server.ts, a hub's server/shared/db-client.ts. */
import { Pool } from 'pg';
import type { Db } from '.';
import { createClient } from './query/client';
import { canPrepare } from './query/session';

export function openDatabase(connectionString: string, options: { max: number }): Db.Database {
  return createClient({
    pool: new Pool({ connectionString, max: options.max }),
    prepare: canPrepare(connectionString),
  });
}
