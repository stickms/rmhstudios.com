import { sql } from 'drizzle-orm';
import {
  bigint,
  boolean,
  date,
  doublePrecision,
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

export const deadlockBuildVisibilityEnum = pgEnum('deadlock_build_visibility', ['PRIVATE', 'UNLISTED', 'PUBLIC']);

export type DeadlockBuildVisibility = (typeof deadlockBuildVisibilityEnum.enumValues)[number];

export const deadlockStackMember = pgTable(
  'deadlock_stack_member',
  {
    accountId: integer().notNull(),
    displayName: varchar({ length: 48 }),
    nickname: varchar({ length: 32 }),
    bio: varchar({ length: 240 }),
    sortOrder: integer().notNull().default(0),
    addedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deadlock_stack_member_pkey', columns: [t.accountId] }),
    foreignKey({
      name: 'deadlock_stack_member_accountId_fkey',
      columns: [t.accountId],
      foreignColumns: [deadlockPlayer.accountId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const deadlockSettings = pgTable(
  'deadlock_settings',
  {
    id: integer().notNull().default(1),
    rankedWeight: doublePrecision().notNull().default(1),
    unrankedWeight: doublePrecision().notNull().default(0.7),
    brawlWeight: doublePrecision().notNull().default(0.3),
    updatedById: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'deadlock_settings_pkey', columns: [t.id] })],
);

export const deadlockPlayer = pgTable(
  'deadlock_player',
  {
    accountId: integer().notNull(),
    personaName: varchar({ length: 128 }),
    avatarUrl: varchar({ length: 512 }),
    profileUrl: varchar({ length: 512 }),
    countryCode: varchar({ length: 8 }),
    rankBadge: integer().notNull().default(0),
    heroStats: jsonb().$type<JsonValue>(),
    mateStats: jsonb().$type<JsonValue>(),
    lastSyncedAt: timestamp({ precision: 3 }),
    lastSyncError: varchar({ length: 300 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'deadlock_player_pkey', columns: [t.accountId] })],
);

export const deadlockPlayerMatch = pgTable(
  'deadlock_player_match',
  {
    accountId: integer().notNull(),
    matchId: bigint({ mode: 'bigint' }).notNull(),
    heroId: integer().notNull(),
    startedAt: timestamp({ precision: 3 }).notNull(),
    durationS: integer().notNull(),
    gameMode: integer().notNull(),
    matchMode: integer().notNull(),
    team: integer().notNull(),
    won: boolean().notNull(),
    kills: integer().notNull(),
    deaths: integer().notNull(),
    assists: integer().notNull(),
    netWorth: integer().notNull(),
    lastHits: integer().notNull(),
    denies: integer().notNull(),
    heroLevel: integer().notNull(),
    abandonedS: integer(),
    rankBadge: integer(),
    rankDelta: integer(),
    details: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deadlock_player_match_pkey', columns: [t.accountId, t.matchId] }),
    index('deadlock_player_match_accountId_startedAt_idx').on(t.accountId, t.startedAt.desc().nullsFirst()),
    index('deadlock_player_match_matchId_idx').on(t.matchId),
    index('deadlock_player_match_startedAt_idx').on(t.startedAt),
    foreignKey({
      name: 'deadlock_player_match_accountId_fkey',
      columns: [t.accountId],
      foreignColumns: [deadlockPlayer.accountId],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const deadlockBriefing = pgTable(
  'deadlock_briefing',
  {
    day: date({ mode: 'date' }).notNull(),
    body: text().notNull(),
    facts: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'deadlock_briefing_pkey', columns: [t.day] })],
);

export const deadlockBuild = pgTable(
  'deadlock_build',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    slug: varchar({ length: 16 }).notNull(),
    heroId: integer().notNull(),
    name: varchar({ length: 80 }).notNull(),
    description: varchar({ length: 2000 }).notNull().default(''),
    phases: jsonb().$type<JsonValue>().notNull(),
    abilityOrder: bigint({ mode: 'bigint' }).array(),
    itemIds: bigint({ mode: 'bigint' }).array(),
    visibility: deadlockBuildVisibilityEnum().notNull().default('PRIVATE'),
    source: varchar({ length: 12 }).notNull().default('site'),
    gameBuildId: integer(),
    gameVersion: integer(),
    forkOfId: text(),
    saveCount: integer().notNull().default(0),
    forkCount: integer().notNull().default(0),
    moderatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deadlock_build_pkey', columns: [t.id] }),
    uniqueIndex('deadlock_build_slug_key').on(t.slug),
    index('deadlock_build_visibility_updatedAt_idx').on(t.visibility, t.updatedAt.desc().nullsFirst()),
    index('deadlock_build_visibility_saveCount_idx').on(t.visibility, t.saveCount.desc().nullsFirst()),
    index('deadlock_build_visibility_heroId_idx').on(t.visibility, t.heroId),
    index('deadlock_build_ownerId_updatedAt_idx').on(t.ownerId, t.updatedAt.desc().nullsFirst()),
    index('deadlock_build_forkOfId_idx').on(t.forkOfId),
    index('deadlock_build_itemIds_idx').using('gin', t.itemIds),
    foreignKey({ name: 'deadlock_build_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deadlock_build_forkOfId_fkey', columns: [t.forkOfId], foreignColumns: [deadlockBuild.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const deadlockBuildSave = pgTable(
  'deadlock_build_save',
  {
    userId: text().notNull(),
    buildId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deadlock_build_save_pkey', columns: [t.userId, t.buildId] }),
    index('deadlock_build_save_buildId_idx').on(t.buildId),
    index('deadlock_build_save_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'deadlock_build_save_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deadlock_build_save_buildId_fkey', columns: [t.buildId], foreignColumns: [deadlockBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
