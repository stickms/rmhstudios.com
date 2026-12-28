import { sql } from 'drizzle-orm';
import {
  index,
  integer,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid } from './columns';

export const fanoutStatusEnum = pgEnum('FanoutStatus', ['RUNNING', 'DONE', 'FAILED']);

export type FanoutStatus = (typeof fanoutStatusEnum.enumValues)[number];

export const fanoutRun = pgTable(
  'fanout_run',
  {
    id: text().notNull().$defaultFn(cuid),
    kind: varchar({ length: 24 }).notNull(),
    subjectId: varchar({ length: 64 }).notNull(),
    cursor: text(),
    sent: integer().notNull().default(0),
    collapsed: integer().notNull().default(0),
    scanned: integer().notNull().default(0),
    status: fanoutStatusEnum().notNull().default('RUNNING'),
    heartbeatAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    reclaims: integer().notNull().default(0),
    claimedAt: timestamp({ precision: 3 }),
    reclaimedAt: timestamp({ precision: 3 }),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'fanout_run_pkey', columns: [t.id] }),
    index('fanout_run_status_heartbeatAt_idx').on(t.status, t.heartbeatAt),
    uniqueIndex('fanout_run_kind_subjectId_key').on(t.kind, t.subjectId),
  ],
);
