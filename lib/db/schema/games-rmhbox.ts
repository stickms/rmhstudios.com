import { sql } from 'drizzle-orm';
import {
  boolean,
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

export const rMHboxProfile = pgTable(
  'rmhbox_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    totalGamesPlayed: integer().notNull().default(0),
    totalWins: integer().notNull().default(0),
    totalScore: integer().notNull().default(0),
    totalPlayTimeMs: integer().notNull().default(0),
    minigameStats: jsonb().$type<JsonValue>().notNull().default({}),
    currentWinStreak: integer().notNull().default(0),
    bestWinStreak: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_profile_pkey', columns: [t.id] }),
    uniqueIndex('rmhbox_profile_userId_key').on(t.userId),
    index('rmhbox_profile_totalWins_idx').on(t.totalWins.desc().nullsFirst()),
    index('rmhbox_profile_totalScore_idx').on(t.totalScore.desc().nullsFirst()),
    foreignKey({ name: 'rmhbox_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rMHboxMatch = pgTable(
  'rmhbox_match',
  {
    id: text().notNull().$defaultFn(cuid),
    minigameId: text().notNull(),
    lobbyId: text().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    endedAt: timestamp({ precision: 3 }),
    durationMs: integer(),
    winnerUserId: text(),
    playerCount: integer().notNull(),
    gameLog: jsonb().$type<JsonValue>(),
    results: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_match_pkey', columns: [t.id] }),
    index('rmhbox_match_minigameId_idx').on(t.minigameId),
    index('rmhbox_match_startedAt_idx').on(t.startedAt.desc().nullsFirst()),
    index('rmhbox_match_lobbyId_idx').on(t.lobbyId),
    index('rmhbox_match_winnerUserId_idx').on(t.winnerUserId),
  ],
);

export const rMHboxMatchPlayer = pgTable(
  'rmhbox_match_player',
  {
    id: text().notNull().$defaultFn(cuid),
    matchId: text().notNull(),
    profileId: text().notNull(),
    userId: text().notNull(),
    userName: text().notNull(),
    rank: integer().notNull(),
    score: integer().notNull(),
    wasWinner: boolean().notNull().default(false),
    stats: jsonb().$type<JsonValue>().notNull().default({}),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_match_player_pkey', columns: [t.id] }),
    index('rmhbox_match_player_profileId_idx').on(t.profileId),
    index('rmhbox_match_player_userId_idx').on(t.userId),
    index('rmhbox_match_player_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    uniqueIndex('rmhbox_match_player_matchId_userId_key').on(t.matchId, t.userId),
    foreignKey({ name: 'rmhbox_match_player_matchId_fkey', columns: [t.matchId], foreignColumns: [rMHboxMatch.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'rmhbox_match_player_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [rMHboxProfile.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhboxPack = pgTable(
  'rmhbox_pack',
  {
    id: text().notNull().$defaultFn(cuid),
    code: varchar({ length: 6 }).notNull(),
    ownerId: text().notNull(),
    name: varchar({ length: 60 }).notNull(),
    game: varchar({ length: 24 }).notNull().default('wit-war'),
    prompts: jsonb().$type<JsonValue>().notNull(),
    promptCount: integer().notNull(),
    featured: boolean().notNull().default(false),
    hidden: boolean().notNull().default(false),
    reportCount: integer().notNull().default(0),
    moderatedAt: timestamp({ precision: 3 }),
    autoHiddenAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_pack_pkey', columns: [t.id] }),
    uniqueIndex('rmhbox_pack_code_key').on(t.code),
    index('rmhbox_pack_ownerId_createdAt_idx').on(t.ownerId, t.createdAt),
    index('rmhbox_pack_hidden_featured_createdAt_idx').on(t.hidden, t.featured, t.createdAt),
    foreignKey({ name: 'rmhbox_pack_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhboxPackReport = pgTable(
  'rmhbox_pack_report',
  {
    id: text().notNull().$defaultFn(cuid),
    packId: text().notNull(),
    reporterId: text().notNull(),
    reason: varchar({ length: 200 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_pack_report_pkey', columns: [t.id] }),
    index('rmhbox_pack_report_reporterId_idx').on(t.reporterId),
    uniqueIndex('rmhbox_pack_report_packId_reporterId_key').on(t.packId, t.reporterId),
    foreignKey({ name: 'rmhbox_pack_report_packId_fkey', columns: [t.packId], foreignColumns: [rmhboxPack.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhbox_pack_report_reporterId_fkey', columns: [t.reporterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhboxSettingsPreset = pgTable(
  'rmhbox_settings_preset',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    minigameId: varchar({ length: 40 }).notNull(),
    name: varchar({ length: 40 }).notNull(),
    values: jsonb().$type<JsonValue>().notNull(),
    isDefault: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhbox_settings_preset_pkey', columns: [t.id] }),
    uniqueIndex('rmhbox_settings_preset_userId_minigameId_name_key').on(t.userId, t.minigameId, t.name),
    foreignKey({ name: 'rmhbox_settings_preset_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
