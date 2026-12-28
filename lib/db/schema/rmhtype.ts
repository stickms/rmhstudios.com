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
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const rmhTypeProfile = pgTable(
  'rmhtype_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    difficulty: text().notNull().default('medium'),
    totalGamesPlayed: integer().notNull().default(0),
    totalWins: integer().notNull().default(0),
    bestWpm: doublePrecision().notNull().default(0),
    bestWpmAccuracy: doublePrecision().notNull().default(0),
    avgWpm: doublePrecision().notNull().default(0),
    bestAccuracy: doublePrecision().notNull().default(0),
    avgAccuracy: doublePrecision().notNull().default(0),
    totalCharsTyped: integer().notNull().default(0),
    totalTimeMs: integer().notNull().default(0),
    currentStreak: integer().notNull().default(0),
    bestStreak: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_profile_pkey', columns: [t.id] }),
    index('rmhtype_profile_difficulty_bestWpm_idx').on(t.difficulty, t.bestWpm.desc().nullsFirst()),
    index('rmhtype_profile_totalWins_idx').on(t.totalWins.desc().nullsFirst()),
    uniqueIndex('rmhtype_profile_userId_difficulty_key').on(t.userId, t.difficulty),
    foreignKey({ name: 'rmhtype_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeMatch = pgTable(
  'rmhtype_match',
  {
    id: text().notNull().$defaultFn(cuid),
    roomId: text().notNull(),
    difficulty: text().notNull(),
    passageId: text().notNull(),
    passageLength: text().notNull(),
    rounds: integer().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    endedAt: timestamp({ precision: 3 }),
    durationMs: integer(),
    winnerUserId: text(),
    playerCount: integer().notNull(),
    isSolo: boolean().notNull().default(false),
    results: jsonb().$type<JsonValue>().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_match_pkey', columns: [t.id] }),
    index('rmhtype_match_startedAt_idx').on(t.startedAt.desc().nullsFirst()),
    index('rmhtype_match_winnerUserId_idx').on(t.winnerUserId),
  ],
);

export const rmhTypeMatchPlayer = pgTable(
  'rmhtype_match_player',
  {
    id: text().notNull().$defaultFn(cuid),
    matchId: text().notNull(),
    profileId: text().notNull(),
    userId: text().notNull(),
    userName: text().notNull(),
    rank: integer().notNull(),
    wpm: doublePrecision().notNull(),
    accuracy: doublePrecision().notNull(),
    timeMs: integer().notNull(),
    score: integer().notNull(),
    wasWinner: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_match_player_pkey', columns: [t.id] }),
    index('rmhtype_match_player_profileId_idx').on(t.profileId),
    index('rmhtype_match_player_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('rmhtype_match_player_wpm_idx').on(t.wpm.desc().nullsFirst()),
    uniqueIndex('rmhtype_match_player_matchId_userId_key').on(t.matchId, t.userId),
    foreignKey({ name: 'rmhtype_match_player_matchId_fkey', columns: [t.matchId], foreignColumns: [rmhTypeMatch.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'rmhtype_match_player_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [rmhTypeProfile.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeKeyStat = pgTable(
  'rmhtype_key_stat',
  {
    userId: text().notNull(),
    key: varchar({ length: 4 }).notNull(),
    layout: varchar({ length: 16 }).notNull().default('qwerty'),
    attempts: integer().notNull().default(0),
    errors: integer().notNull().default(0),
    totalMs: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_key_stat_pkey', columns: [t.userId, t.key, t.layout] }),
    foreignKey({ name: 'rmhtype_key_stat_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeLessonProgress = pgTable(
  'rmhtype_lesson_progress',
  {
    userId: text().notNull(),
    lessonId: varchar({ length: 32 }).notNull(),
    bestWpm: doublePrecision().notNull(),
    bestAccuracy: doublePrecision().notNull(),
    stars: integer().notNull(),
    attempts: integer().notNull().default(0),
    completedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_lesson_progress_pkey', columns: [t.userId, t.lessonId] }),
    foreignKey({ name: 'rmhtype_lesson_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeDailyEntry = pgTable(
  'rmhtype_daily_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    day: varchar({ length: 8 }).notNull(),
    passageId: text().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
    wpm: doublePrecision(),
    accuracy: doublePrecision(),
    timeMs: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_daily_entry_pkey', columns: [t.id] }),
    index('rmhtype_daily_entry_day_wpm_idx').on(t.day, t.wpm.desc().nullsFirst()),
    uniqueIndex('rmhtype_daily_entry_userId_day_key').on(t.userId, t.day),
    foreignKey({ name: 'rmhtype_daily_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeGhost = pgTable(
  'rmhtype_ghost',
  {
    userId: text().notNull(),
    passageId: text().notNull(),
    wpm: doublePrecision().notNull(),
    timeMs: integer().notNull(),
    samples: integer().array(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_ghost_pkey', columns: [t.userId, t.passageId] }),
    index('rmhtype_ghost_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'rmhtype_ghost_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeText = pgTable(
  'rmhtype_text',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    body: varchar({ length: 3000 }).notNull(),
    bestWpm: doublePrecision(),
    bestAccuracy: doublePrecision(),
    runs: integer().notNull().default(0),
    lastRunAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_text_pkey', columns: [t.id] }),
    index('rmhtype_text_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'rmhtype_text_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeTextRun = pgTable(
  'rmhtype_text_run',
  {
    id: text().notNull().$defaultFn(cuid),
    textId: text().notNull(),
    userId: text().notNull(),
    wpm: doublePrecision().notNull(),
    accuracy: doublePrecision().notNull(),
    timeMs: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_text_run_pkey', columns: [t.id] }),
    index('rmhtype_text_run_textId_createdAt_idx').on(t.textId, t.createdAt),
    index('rmhtype_text_run_userId_idx').on(t.userId),
    foreignKey({ name: 'rmhtype_text_run_textId_fkey', columns: [t.textId], foreignColumns: [rmhTypeText.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtype_text_run_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeChallenge = pgTable(
  'rmhtype_challenge',
  {
    id: text().notNull().$defaultFn(cuid),
    challengerId: text().notNull(),
    opponentId: text().notNull(),
    passageId: varchar({ length: 64 }).notNull(),
    challengerWpm: doublePrecision().notNull(),
    challengerAccuracy: doublePrecision().notNull(),
    challengerTimeMs: integer().notNull(),
    samples: integer().array(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    opponentWpm: doublePrecision(),
    opponentAccuracy: doublePrecision(),
    opponentTimeMs: integer(),
    outcome: varchar({ length: 12 }),
    finished: boolean(),
    raceStartedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    settledAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_challenge_pkey', columns: [t.id] }),
    index('rmhtype_challenge_opponentId_status_idx').on(t.opponentId, t.status),
    index('rmhtype_challenge_challengerId_status_idx').on(t.challengerId, t.status),
    index('rmhtype_challenge_status_expiresAt_idx').on(t.status, t.expiresAt),
    foreignKey({ name: 'rmhtype_challenge_challengerId_fkey', columns: [t.challengerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmhtype_challenge_opponentId_fkey', columns: [t.opponentId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhTypeChallengeOptOut = pgTable(
  'rmhtype_challenge_opt_out',
  {
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhtype_challenge_opt_out_pkey', columns: [t.userId] }),
    foreignKey({ name: 'rmhtype_challenge_opt_out_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
