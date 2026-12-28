import { defineConfig } from 'drizzle-kit';

/**
 * For `pnpm db:studio`, a browser over the local database. Migrations are written by `pnpm db:migration` and applied by
 * scripts/db/migrate.mjs, not by `drizzle-kit generate`, `push` or `migrate`: those scripts say why.
 */
export default defineConfig({
  dialect: 'postgresql',
  schema: './lib/db/schema/tables.ts',
  out: './drizzle',
  dbCredentials: { url: process.env.DATABASE_DIRECT_URL || process.env.DATABASE_URL || '' },
});
