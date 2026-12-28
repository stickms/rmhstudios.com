import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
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

export const deletionHold = pgTable(
  'deletion_hold',
  {
    userId: text().notNull(),
    keyIds: text().array().default([]),
    webhookIds: text().array().default([]),
    subscriptionIds: text().array().default([]),
    billingSyncedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deletion_hold_pkey', columns: [t.userId] }),
    foreignKey({ name: 'deletion_hold_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const accountErasureAttempt = pgTable(
  'account_erasure_attempt',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    trigger: varchar({ length: 8 }).notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    ok: boolean(),
    errorName: varchar({ length: 120 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'account_erasure_attempt_pkey', columns: [t.id] }),
    index('account_erasure_attempt_userId_startedAt_idx').on(t.userId, t.startedAt),
    index('account_erasure_attempt_startedAt_idx').on(t.startedAt),
  ],
);
