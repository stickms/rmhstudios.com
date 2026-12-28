import { sql } from 'drizzle-orm';
import {
  boolean,
  doublePrecision,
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
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue, uuidv4 } from './columns';
import { user } from './auth';

export const altairPlayer = pgTable(
  'AltairPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    bestTime: doublePrecision().notNull().default(0),
    totalKills: integer().notNull().default(0),
    totalXP: integer().notNull().default(0),
    totalGold: integer().notNull().default(0),
    totalTimeSurvived: doublePrecision().notNull().default(0),
    gamesPlayed: integer().notNull().default(1),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'AltairPlayer_pkey', columns: [t.id] }),
    uniqueIndex('AltairPlayer_username_key').on(t.username),
    uniqueIndex('AltairPlayer_userId_key').on(t.userId),
    index('idx_altair_best_time').on(t.bestTime.desc().nullsFirst()),
    index('idx_altair_kills').on(t.totalKills.desc().nullsFirst()),
    index('idx_altair_xp').on(t.totalXP.desc().nullsFirst()),
    index('idx_altair_gold').on(t.totalGold.desc().nullsFirst()),
    index('idx_altair_survival').on(t.totalTimeSurvived.desc().nullsFirst()),
    foreignKey({ name: 'AltairPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const altairMetaProgress = pgTable(
  'altair_meta_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    coins: integer().notNull().default(0),
    coinAllowance: integer().notNull().default(8000),
    coinAllowanceAt: timestamp({ precision: 3 }),
    upgrades: jsonb().$type<JsonValue>().notNull().default({}),
    unlockedClasses: jsonb().$type<JsonValue>().notNull().default(['knight', 'arcanist', 'ranger']),
    doubleTimeUnlocked: boolean().notNull().default(false),
    classFirstClears: jsonb().$type<JsonValue>().notNull().default([]),
    totalRunsPlayed: integer().notNull().default(0),
    bestTimeSurvived: doublePrecision().notNull().default(0),
    bestKills: integer().notNull().default(0),
    bossesDefeated: jsonb().$type<JsonValue>().notNull().default([]),
    bestiary: jsonb().$type<JsonValue>().notNull().default({}),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'altair_meta_progress_pkey', columns: [t.id] }),
    uniqueIndex('altair_meta_progress_userId_key').on(t.userId),
    foreignKey({ name: 'altair_meta_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const altairSoloRun = pgTable(
  'altair_solo_run',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    openUserId: text(),
    seed: integer().notNull(),
    classId: text().notNull(),
    doubleTime: boolean().notNull(),
    loadout: jsonb().$type<JsonValue>().notNull(),
    status: text().notNull().default('open'),
    issuedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    submittedAt: timestamp({ precision: 3 }),
    verifiedAt: timestamp({ precision: 3 }),
    steps: integer(),
    result: jsonb().$type<JsonValue>(),
    rejectReason: text(),
    coinsCredited: integer().notNull().default(0),
    firstClearBonus: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'altair_solo_run_pkey', columns: [t.id] }),
    uniqueIndex('altair_solo_run_openUserId_key').on(t.openUserId),
    index('altair_solo_run_userId_issuedAt_idx').on(t.userId, t.issuedAt.desc().nullsFirst()),
    index('altair_solo_run_userId_classId_firstClearBonus_idx').on(t.userId, t.classId, t.firstClearBonus),
    index('altair_solo_run_status_expiresAt_idx').on(t.status, t.expiresAt),
    foreignKey({ name: 'altair_solo_run_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const altairCoopProfile = pgTable(
  'altair_coop_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    totalCoopRuns: integer().notNull().default(0),
    totalCoopWins: integer().notNull().default(0),
    totalRevivesGiven: integer().notNull().default(0),
    totalRevivesReceived: integer().notNull().default(0),
    totalCoopKills: integer().notNull().default(0),
    totalCoopCoins: integer().notNull().default(0),
    favoriteClassId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'altair_coop_profile_pkey', columns: [t.id] }),
    uniqueIndex('altair_coop_profile_userId_key').on(t.userId),
    index('altair_coop_profile_totalCoopWins_idx').on(t.totalCoopWins.desc().nullsFirst()),
    index('altair_coop_profile_totalRevivesGiven_idx').on(t.totalRevivesGiven.desc().nullsFirst()),
    foreignKey({ name: 'altair_coop_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const altairMatch = pgTable(
  'altair_match',
  {
    id: text().notNull().$defaultFn(cuid),
    lobbyId: text().notNull(),
    runId: text(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    endedAt: timestamp({ precision: 3 }),
    durationMs: integer(),
    playerCount: integer().notNull(),
    doubleTime: boolean().notNull().default(false),
    victory: boolean().notNull().default(false),
    sharedKills: integer().notNull().default(0),
    bossesDefeated: text().array().default([]),
    results: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'altair_match_pkey', columns: [t.id] }),
    uniqueIndex('altair_match_runId_key').on(t.runId),
    index('altair_match_startedAt_idx').on(t.startedAt.desc().nullsFirst()),
    index('altair_match_lobbyId_idx').on(t.lobbyId),
  ],
);

export const altairMatchPlayer = pgTable(
  'altair_match_player',
  {
    id: text().notNull().$defaultFn(cuid),
    matchId: text().notNull(),
    userId: text().notNull(),
    userName: text().notNull(),
    classId: text().notNull(),
    slot: integer().notNull(),
    finalLevel: integer().notNull().default(1),
    kills: integer().notNull().default(0),
    coinsEarned: integer().notNull().default(0),
    timeSurvived: doublePrecision().notNull().default(0),
    wasDowned: boolean().notNull().default(false),
    wasRevived: boolean().notNull().default(false),
    revivesGiven: integer().notNull().default(0),
    wasAliveAtEnd: boolean().notNull().default(true),
    stats: jsonb().$type<JsonValue>().notNull().default({}),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'altair_match_player_pkey', columns: [t.id] }),
    index('altair_match_player_userId_idx').on(t.userId),
    index('altair_match_player_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    uniqueIndex('altair_match_player_matchId_userId_key').on(t.matchId, t.userId),
    foreignKey({ name: 'altair_match_player_matchId_fkey', columns: [t.matchId], foreignColumns: [altairMatch.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'altair_match_player_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
