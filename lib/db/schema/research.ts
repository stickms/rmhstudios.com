import { sql } from 'drizzle-orm';
import {
  boolean,
  foreignKey,
  index,
  integer,
  jsonb,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const researchReadStatusEnum = pgEnum('ResearchReadStatus', ['to_read', 'reading', 'done']);

export type ResearchReadStatus = (typeof researchReadStatusEnum.enumValues)[number];

export const researchAuthorMetric = pgTable(
  'research_author_metric',
  {
    authorId: varchar({ length: 24 }).notNull(),
    name: varchar({ length: 300 }).notNull(),
    institution: varchar({ length: 300 }),
    fieldId: integer(),
    works: integer().notNull().default(0),
    citations: integer().notNull().default(0),
    h: integer(),
    r: integer().notNull().default(0),
    status: varchar({ length: 12 }).notNull(),
    progressDone: integer().notNull().default(0),
    progressTotal: integer().notNull().default(0),
    state: jsonb().$type<JsonValue>(),
    error: varchar({ length: 300 }),
    requestedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    computedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'research_author_metric_pkey', columns: [t.authorId] }),
    index('research_author_metric_status_r_idx').on(t.status, t.r.desc().nullsFirst()),
    index('research_author_metric_fieldId_r_idx').on(t.fieldId, t.r.desc().nullsFirst()),
  ],
);

export const researchSavedWork = pgTable(
  'research_saved_work',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    workId: varchar({ length: 40 }).notNull(),
    title: varchar({ length: 600 }).notNull(),
    authors: varchar({ length: 600 }).notNull(),
    year: integer(),
    venue: varchar({ length: 300 }),
    doi: varchar({ length: 200 }),
    fieldId: integer(),
    citation: jsonb().$type<JsonValue>().notNull(),
    tags: text().array().default([]),
    note: varchar({ length: 4000 }).notNull().default(''),
    status: researchReadStatusEnum().notNull().default('to_read'),
    lastPage: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'research_saved_work_pkey', columns: [t.id] }),
    index('research_saved_work_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    uniqueIndex('research_saved_work_userId_workId_key').on(t.userId, t.workId),
    foreignKey({ name: 'research_saved_work_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const researchHighlight = pgTable(
  'research_highlight',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    savedWorkId: text().notNull(),
    page: integer().notNull(),
    startOffset: integer().notNull(),
    endPage: integer().notNull(),
    endOffset: integer().notNull(),
    exact: varchar({ length: 2000 }).notNull(),
    prefix: varchar({ length: 64 }).notNull().default(''),
    suffix: varchar({ length: 64 }).notNull().default(''),
    section: varchar({ length: 200 }),
    origin: varchar({ length: 8 }).notNull(),
    tag: varchar({ length: 12 }).notNull().default('none'),
    note: varchar({ length: 4000 }).notNull().default(''),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'research_highlight_pkey', columns: [t.id] }),
    index('research_highlight_userId_savedWorkId_page_idx').on(t.userId, t.savedWorkId, t.page),
    index('research_highlight_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    index('research_highlight_savedWorkId_idx').on(t.savedWorkId),
    foreignKey({ name: 'research_highlight_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'research_highlight_savedWorkId_fkey',
      columns: [t.savedWorkId],
      foreignColumns: [researchSavedWork.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const researchWatch = pgTable(
  'research_watch',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    picks: varchar({ length: 200 }).notNull(),
    names: jsonb().$type<JsonValue>().notNull(),
    email: boolean().notNull().default(true),
    lastRunAt: timestamp({ precision: 3 }),
    sentIds: text().array().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'research_watch_pkey', columns: [t.id] }),
    index('research_watch_email_lastRunAt_idx').on(t.email, t.lastRunAt),
    uniqueIndex('research_watch_userId_picks_key').on(t.userId, t.picks),
    foreignKey({ name: 'research_watch_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
