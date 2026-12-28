import { sql } from 'drizzle-orm';
import {
  bigserial,
  foreignKey,
  index,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  varchar,
} from 'drizzle-orm/pg-core';
import { user } from './auth';

export const syncTombstone = pgTable(
  'sync_tombstone',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    entityId: varchar({ length: 200 }).notNull(),
    deletedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'sync_tombstone_pkey', columns: [t.id] }),
    index('sync_tombstone_userId_kind_deletedAt_idx').on(t.userId, t.kind, t.deletedAt),
    index('sync_tombstone_deletedAt_idx').on(t.deletedAt),
    foreignKey({ name: 'sync_tombstone_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
