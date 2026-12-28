import { sql } from 'drizzle-orm';
import {
  foreignKey,
  index,
  integer,
  jsonb,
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

export const studioProject = pgTable(
  'studio_project',
  {
    id: varchar({ length: 64 }).notNull(),
    userId: text().notNull(),
    name: varchar({ length: 80 }).notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
    sizeBytes: integer().notNull(),
    revision: integer().notNull().default(1),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_project_pkey', columns: [t.id] }),
    index('studio_project_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'studio_project_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studioProjectRevision = pgTable(
  'studio_project_revision',
  {
    id: text().notNull().$defaultFn(cuid),
    projectId: varchar({ length: 64 }).notNull(),
    userId: text().notNull(),
    revision: integer().notNull(),
    name: varchar({ length: 80 }).notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
    sizeBytes: integer().notNull(),
    trackCount: integer().notNull(),
    savedAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_project_revision_pkey', columns: [t.id] }),
    index('studio_project_revision_userId_savedAt_idx').on(t.userId, t.savedAt),
    uniqueIndex('studio_project_revision_projectId_revision_key').on(t.projectId, t.revision),
    foreignKey({
      name: 'studio_project_revision_projectId_fkey',
      columns: [t.projectId],
      foreignColumns: [studioProject.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studioProjectShare = pgTable(
  'studio_project_share',
  {
    id: text().notNull().$defaultFn(cuid),
    token: varchar({ length: 32 }).notNull(),
    userId: text().notNull(),
    projectId: varchar({ length: 64 }).notNull(),
    name: varchar({ length: 80 }).notNull(),
    data: jsonb().$type<JsonValue>(),
    sizeBytes: integer().notNull(),
    trackCount: integer().notNull(),
    missingSamples: integer().notNull(),
    openCount: integer().notNull().default(0),
    revokedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_project_share_pkey', columns: [t.id] }),
    uniqueIndex('studio_project_share_token_key').on(t.token),
    index('studio_project_share_userId_createdAt_idx').on(t.userId, t.createdAt),
    foreignKey({ name: 'studio_project_share_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studioProjectShareOpen = pgTable(
  'studio_project_share_open',
  {
    shareId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_project_share_open_pkey', columns: [t.shareId, t.userId] }),
    index('studio_project_share_open_userId_idx').on(t.userId),
    foreignKey({
      name: 'studio_project_share_open_shareId_fkey',
      columns: [t.shareId],
      foreignColumns: [studioProjectShare.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
