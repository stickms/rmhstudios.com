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

export const versecraftSave = pgTable(
  'versecraft_save',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    saveData: jsonb().$type<JsonValue>().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_save_pkey', columns: [t.id] }),
    uniqueIndex('versecraft_save_userId_key').on(t.userId),
    foreignKey({ name: 'versecraft_save_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const versecraftProgress = pgTable(
  'versecraft_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    completedChapters: jsonb().$type<JsonValue>().notNull().default([]),
    unlockedEndings: jsonb().$type<JsonValue>().notNull().default([]),
    completedRoutes: jsonb().$type<JsonValue>().notNull().default([]),
    totalPoemsWritten: integer().notNull().default(0),
    totalPlaytime: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_progress_pkey', columns: [t.id] }),
    uniqueIndex('versecraft_progress_userId_key').on(t.userId),
    foreignKey({ name: 'versecraft_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const versecraftWorld = pgTable(
  'versecraft_world',
  {
    id: text().notNull().$defaultFn(cuid),
    seed: text().notNull(),
    mcPrompt: text().notNull().default(''),
    source: text().notNull().default('fallback'),
    world: jsonb().$type<JsonValue>().notNull(),
    createdBy: text(),
    plays: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_world_pkey', columns: [t.id] }),
    uniqueIndex('versecraft_world_seed_key').on(t.seed),
    index('versecraft_world_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
  ],
);

export const versecraftGenChapter = pgTable(
  'versecraft_gen_chapter',
  {
    id: text().notNull().$defaultFn(cuid),
    seed: text().notNull(),
    index: integer().notNull(),
    choicePathHash: text().notNull().default(''),
    source: text().notNull().default('fallback'),
    content: jsonb().$type<JsonValue>().notNull(),
    ledger: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_gen_chapter_pkey', columns: [t.id] }),
    uniqueIndex('versecraft_gen_chapter_seed_index_choicePathHash_key').on(t.seed, t.index, t.choicePathHash),
    foreignKey({ name: 'versecraft_gen_chapter_seed_fkey', columns: [t.seed], foreignColumns: [versecraftWorld.seed] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const versecraftSeedListing = pgTable(
  'versecraft_seed_listing',
  {
    id: text().notNull().$defaultFn(cuid),
    seed: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    authorId: text().notNull(),
    ratingSum: integer().notNull().default(0),
    ratingCount: integer().notNull().default(0),
    forks: integer().notNull().default(0),
    moderatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_seed_listing_pkey', columns: [t.id] }),
    uniqueIndex('versecraft_seed_listing_seed_key').on(t.seed),
    index('versecraft_seed_listing_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    index('versecraft_seed_listing_authorId_idx').on(t.authorId),
    foreignKey({ name: 'versecraft_seed_listing_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'versecraft_seed_listing_seed_fkey', columns: [t.seed], foreignColumns: [versecraftWorld.seed] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const versecraftSeedRating = pgTable(
  'versecraft_seed_rating',
  {
    listingId: text().notNull(),
    userId: text().notNull(),
    stars: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'versecraft_seed_rating_pkey', columns: [t.listingId, t.userId] }),
    index('versecraft_seed_rating_userId_idx').on(t.userId),
    foreignKey({
      name: 'versecraft_seed_rating_listingId_fkey',
      columns: [t.listingId],
      foreignColumns: [versecraftSeedListing.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'versecraft_seed_rating_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
