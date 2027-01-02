import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
  bytea,
  check,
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
  serial,
  smallint,
  text,
  timestamp,
  uniqueIndex,
  uuid,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue, uuidv4, uuidv7 } from './columns';
import { user } from './auth';

export const electionRoomVisibilityEnum = pgEnum('ElectionRoomVisibility', ['PUBLIC', 'PRIVATE']);

export type ElectionRoomVisibility = (typeof electionRoomVisibilityEnum.enumValues)[number];

export const laundryPlayer = pgTable(
  'LaundryPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highScore: integer().notNull().default(0),
    gamesPlayed: integer().notNull().default(1),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    versusWins: integer().notNull().default(0),
    versusPlayed: integer().notNull().default(0),
    versusBest: integer().notNull().default(0),
    bestCombo: integer().notNull().default(0),
    totalSorted: integer().notNull().default(0),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'LaundryPlayer_pkey', columns: [t.id] }),
    uniqueIndex('LaundryPlayer_username_key').on(t.username),
    uniqueIndex('LaundryPlayer_userId_key').on(t.userId),
    index('idx_laundry_high_score').on(t.highScore.desc().nullsFirst()),
    index('idx_laundry_versus_wins').on(t.versusWins.desc().nullsFirst()),
    foreignKey({ name: 'LaundryPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dailyPuzzleScore = pgTable(
  'daily_puzzle_score',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gameMode: text().notNull(),
    dateKey: text().notNull(),
    score: integer().notNull().default(0),
    moves: integer(),
    hintUsed: boolean().default(false),
    dnf: boolean().default(false),
    resultJson: jsonb().$type<JsonValue>(),
    timeSeconds: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'daily_puzzle_score_pkey', columns: [t.id] }),
    index('daily_puzzle_score_gameMode_dateKey_score_idx').on(t.gameMode, t.dateKey, t.score.desc().nullsFirst()),
    index('daily_puzzle_score_gameMode_dateKey_moves_idx').on(t.gameMode, t.dateKey, t.moves),
    index('daily_puzzle_score_gameMode_dateKey_timeSeconds_idx').on(t.gameMode, t.dateKey, t.timeSeconds),
    uniqueIndex('daily_puzzle_score_userId_gameMode_dateKey_key').on(t.userId, t.gameMode, t.dateKey),
    foreignKey({ name: 'daily_puzzle_score_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const globeSetPlayer = pgTable(
  'globeset_player',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    racesPlayed: integer().notNull().default(0),
    racesWon: integer().notNull().default(0),
    bestRaceMs: integer(),
    setsFound: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'globeset_player_pkey', columns: [t.id] }),
    uniqueIndex('globeset_player_userId_key').on(t.userId),
    index('globeset_player_racesWon_idx').on(t.racesWon.desc().nullsFirst()),
    foreignKey({ name: 'globeset_player_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dailyPuzzle = pgTable(
  'daily_puzzle',
  {
    id: text().notNull().$defaultFn(cuid),
    gameMode: text().notNull(),
    dateKey: text().notNull(),
    source: text().notNull().default('deepseek'),
    data: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'daily_puzzle_pkey', columns: [t.id] }),
    uniqueIndex('daily_puzzle_gameMode_dateKey_key').on(t.gameMode, t.dateKey),
  ],
);

export const dailyPuzzleReport = pgTable(
  'daily_puzzle_report',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gameMode: text().notNull(),
    dateKey: text().notNull(),
    kind: text().notNull(),
    note: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    reviewedAt: timestamp({ precision: 3 }),
    reviewOutcome: varchar({ length: 8 }),
    reviewNote: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'daily_puzzle_report_pkey', columns: [t.id] }),
    index('daily_puzzle_report_gameMode_dateKey_idx').on(t.gameMode, t.dateKey),
    uniqueIndex('daily_puzzle_report_userId_gameMode_dateKey_key').on(t.userId, t.gameMode, t.dateKey),
    foreignKey({ name: 'daily_puzzle_report_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const player = pgTable(
  'Player',
  {
    id: text().notNull().$defaultFn(cuid),
    username: text().notNull(),
    totalScore: integer().notNull().default(0),
    gamesPlayed: integer().notNull().default(0),
    skillRating: doublePrecision().notNull().default(0),
    rankedPlays: integer().notNull().default(0),
    skillRatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'Player_pkey', columns: [t.id] }),
    uniqueIndex('Player_username_key').on(t.username),
    uniqueIndex('Player_userId_key').on(t.userId),
    index('Player_skillRating_idx').on(t.skillRating.desc().nullsFirst()),
    foreignKey({ name: 'Player_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const vegaPlayer = pgTable(
  'VegaPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highestLoop: integer().notNull().default(1),
    highestLevel: integer().notNull().default(1),
    gamesPlayed: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'VegaPlayer_pkey', columns: [t.id] }),
    uniqueIndex('VegaPlayer_username_key').on(t.username),
    uniqueIndex('VegaPlayer_userId_key').on(t.userId),
    index('idx_vega_loop').on(t.highestLoop.desc().nullsFirst()),
    index('idx_vega_level').on(t.highestLevel.desc().nullsFirst()),
    foreignKey({ name: 'VegaPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const signalForgePlayer = pgTable(
  'SignalForgePlayer',
  {
    id: uuid()
      .notNull()
      .default(sql`gen_random_uuid()`),
    username: text().notNull(),
    highScore: integer().notNull().default(0),
    floorReached: integer().notNull().default(1),
    gamesPlayed: integer().notNull().default(1),
    savedRunState: jsonb().$type<JsonValue>(),
    updatedAt: timestamp({ precision: 6, withTimezone: true })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'SignalForgePlayer_pkey', columns: [t.id] }),
    uniqueIndex('SignalForgePlayer_username_key').on(t.username),
    uniqueIndex('SignalForgePlayer_userId_key').on(t.userId),
    index('idx_signal_forge_high_score').on(t.highScore.desc().nullsFirst()),
    index('idx_signal_forge_floor').on(t.floorReached.desc().nullsFirst()),
    foreignKey({ name: 'SignalForgePlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const templeOfJoySave = pgTable(
  'temple_of_joy_save',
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
    primaryKey({ name: 'temple_of_joy_save_pkey', columns: [t.id] }),
    uniqueIndex('temple_of_joy_save_userId_key').on(t.userId),
    foreignKey({ name: 'temple_of_joy_save_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameSave = pgTable(
  'game_save',
  {
    id: text().notNull().$defaultFn(uuidv7),
    userId: text().notNull(),
    gameId: text().notNull(),
    saveData: jsonb().$type<JsonValue>().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_save_pkey', columns: [t.id] }),
    uniqueIndex('game_save_userId_gameId_key').on(t.userId, t.gameId),
    foreignKey({ name: 'game_save_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameSaveSnapshot = pgTable(
  'game_save_snapshot',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    gameId: varchar({ length: 48 }).notNull(),
    saveData: jsonb().$type<JsonValue>().notNull(),
    sizeBytes: integer().notNull(),
    reason: varchar({ length: 16 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_save_snapshot_pkey', columns: [t.id] }),
    index('game_save_snapshot_userId_gameId_createdAt_idx').on(t.userId, t.gameId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'game_save_snapshot_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const neonDriftwayPlayer = pgTable(
  'NeonDriftwayPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highScore: integer().notNull().default(0),
    bestDistance: integer().notNull().default(0),
    bestTimeMs: integer().notNull().default(0),
    bestLevel: integer().notNull().default(1),
    gamesPlayed: integer().notNull().default(1),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'NeonDriftwayPlayer_pkey', columns: [t.id] }),
    uniqueIndex('NeonDriftwayPlayer_username_key').on(t.username),
    uniqueIndex('NeonDriftwayPlayer_userId_key').on(t.userId),
    index('idx_neon_driftway_high_score').on(t.highScore.desc().nullsFirst()),
    foreignKey({ name: 'NeonDriftwayPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const nightrailPlayer = pgTable(
  'NightrailPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highScore: integer().notNull().default(0),
    bestDistance: integer().notNull().default(0),
    bestMultiplier: integer().notNull().default(1),
    bestLevel: integer().notNull().default(1),
    runsFinished: integer().notNull().default(0),
    gamesPlayed: integer().notNull().default(1),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'NightrailPlayer_pkey', columns: [t.id] }),
    uniqueIndex('NightrailPlayer_username_key').on(t.username),
    uniqueIndex('NightrailPlayer_userId_key').on(t.userId),
    index('idx_nightrail_high_score').on(t.highScore.desc().nullsFirst()),
    foreignKey({ name: 'NightrailPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const voidBreakerPlayer = pgTable(
  'VoidBreakerPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highScore: integer().notNull().default(0),
    bestWave: integer().notNull().default(0),
    totalKills: integer().notNull().default(0),
    bestTimeMs: integer().notNull().default(0),
    gamesPlayed: integer().notNull().default(1),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'VoidBreakerPlayer_pkey', columns: [t.id] }),
    uniqueIndex('VoidBreakerPlayer_username_key').on(t.username),
    uniqueIndex('VoidBreakerPlayer_userId_key').on(t.userId),
    index('idx_void_breaker_high_score').on(t.highScore.desc().nullsFirst()),
    foreignKey({ name: 'VoidBreakerPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dreamRiftPlayer = pgTable(
  'DreamRiftPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    highScoreEasy: integer().notNull().default(0),
    highScoreNormal: integer().notNull().default(0),
    highScoreHard: integer().notNull().default(0),
    highScoreLunatic: integer().notNull().default(0),
    bestStage: integer().notNull().default(1),
    character: text().notNull().default('rei'),
    gamesPlayed: integer().notNull().default(1),
    totalGraze: integer().notNull().default(0),
    spellsCaptured: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'DreamRiftPlayer_pkey', columns: [t.id] }),
    uniqueIndex('DreamRiftPlayer_username_key').on(t.username),
    uniqueIndex('DreamRiftPlayer_userId_key').on(t.userId),
    index('idx_dream_rift_high_score').on(t.highScoreNormal.desc().nullsFirst()),
    index('idx_dream_rift_best_stage').on(t.bestStage.desc().nullsFirst()),
    foreignKey({ name: 'DreamRiftPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const dreamRiftCoopRun = pgTable(
  'DreamRiftCoopRun',
  {
    id: text().notNull().$defaultFn(uuidv4),
    difficulty: text().notNull().default('normal'),
    combinedScore: integer().notNull().default(0),
    timeSurvived: integer().notNull().default(0),
    stageReached: integer().notNull().default(1),
    cleared: boolean().notNull().default(false),
    playerCount: integer().notNull().default(2),
    players: jsonb().$type<JsonValue>().notNull(),
    hostUserId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    startedAt: timestamp({ precision: 3 }),
    finishedAt: timestamp({ precision: 3 }),
    memberIds: text().array().default([]),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'DreamRiftCoopRun_pkey', columns: [t.id] }),
    index('idx_dream_rift_coop_score').on(t.difficulty, t.combinedScore.desc().nullsFirst()),
    index('idx_dream_rift_coop_time').on(t.difficulty, t.timeSurvived.desc().nullsFirst()),
    index('DreamRiftCoopRun_memberIds_idx').using('gin', t.memberIds),
    foreignKey({ name: 'DreamRiftCoopRun_hostUserId_fkey', columns: [t.hostUserId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const gabrielsHornPlayer = pgTable(
  'GabrielsHornPlayer',
  {
    id: text().notNull().$defaultFn(uuidv4),
    username: text().notNull(),
    gamesPlayed: integer().notNull().default(0),
    wins: integer().notNull().default(0),
    bestHand: integer(),
    hornsSounded: integer().notNull().default(0),
    hornsWon: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
    userId: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'GabrielsHornPlayer_pkey', columns: [t.id] }),
    uniqueIndex('GabrielsHornPlayer_username_key').on(t.username),
    uniqueIndex('GabrielsHornPlayer_userId_key').on(t.userId),
    index('idx_gabriels_horn_wins').on(t.wins.desc().nullsFirst()),
    foreignKey({ name: 'GabrielsHornPlayer_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gamePlaytime = pgTable(
  'game_playtime',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    totalSeconds: integer().notNull().default(0),
    lastHeartbeatAt: timestamp({ precision: 3 }).notNull(),
    lastPlayedAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_playtime_pkey', columns: [t.userId, t.gameId] }),
    index('game_playtime_gameId_totalSeconds_idx').on(t.gameId, t.totalSeconds.desc().nullsFirst()),
    foreignKey({ name: 'game_playtime_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gamePlaytimeDay = pgTable(
  'game_playtime_day',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    day: date({ mode: 'date' }).notNull(),
    seconds: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_playtime_day_pkey', columns: [t.userId, t.gameId, t.day] }),
    index('game_playtime_day_userId_day_idx').on(t.userId, t.day),
    foreignKey({ name: 'game_playtime_day_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameBadge = pgTable(
  'game_badge',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    foil: boolean().notNull().default(false),
    level: smallint().notNull(),
    craftedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_badge_pkey', columns: [t.userId, t.gameId, t.foil] }),
    foreignKey({ name: 'game_badge_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameCollectionItem = pgTable(
  'game_collection_item',
  {
    userId: text().notNull(),
    collection: varchar({ length: 40 }).notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_collection_item_pkey', columns: [t.userId, t.collection, t.gameId] }),
    foreignKey({ name: 'game_collection_item_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameProfileShowcase = pgTable(
  'game_profile_showcase',
  {
    userId: text().notNull(),
    achievementIds: text().array().default([]),
    badges: text().array().default([]),
    background: varchar({ length: 80 }),
    frame: varchar({ length: 80 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_profile_showcase_pkey', columns: [t.userId] }),
    check('game_profile_showcase_max_six', sql`((cardinality("achievementIds") <= 6) AND (cardinality(badges) <= 6))`),
    foreignKey({ name: 'game_profile_showcase_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameThread = pgTable(
  'game_thread',
  {
    id: text().notNull().$defaultFn(cuid),
    gameId: varchar({ length: 64 }).notNull(),
    authorId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 4000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastPostAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    replyCount: integer().notNull().default(0),
    locked: boolean().notNull().default(false),
    pinned: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_thread_pkey', columns: [t.id] }),
    index('game_thread_gameId_pinned_lastPostAt_idx').on(
      t.gameId,
      t.pinned.desc().nullsFirst(),
      t.lastPostAt.desc().nullsFirst(),
    ),
    index('game_thread_authorId_createdAt_idx').on(t.authorId, t.createdAt.desc().nullsFirst()),
    check('game_thread_reply_count_nonneg', sql`("replyCount" >= 0)`),
    foreignKey({ name: 'game_thread_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameThreadPost = pgTable(
  'game_thread_post',
  {
    id: text().notNull().$defaultFn(cuid),
    threadId: text().notNull(),
    authorId: text().notNull(),
    body: varchar({ length: 2000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_thread_post_pkey', columns: [t.id] }),
    index('game_thread_post_threadId_createdAt_idx').on(t.threadId, t.createdAt),
    index('game_thread_post_authorId_createdAt_idx').on(t.authorId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'game_thread_post_threadId_fkey', columns: [t.threadId], foreignColumns: [gameThread.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_thread_post_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameReplay = pgTable(
  'game_replay',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    game: varchar({ length: 32 }).notNull(),
    version: varchar({ length: 16 }).notNull(),
    score: integer(),
    durationMs: integer().notNull(),
    data: jsonb().$type<JsonValue>().notNull(),
    sizeBytes: integer().notNull(),
    visibility: varchar({ length: 8 }).notNull().default('public'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_replay_pkey', columns: [t.id] }),
    index('game_replay_game_score_idx').on(t.game, t.score.desc().nullsFirst()),
    index('game_replay_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'game_replay_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameReview = pgTable(
  'game_review',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gameId: varchar({ length: 40 }).notNull(),
    stars: integer().notNull(),
    body: varchar({ length: 2000 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    moderatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_review_pkey', columns: [t.id] }),
    index('game_review_gameId_createdAt_idx').on(t.gameId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('game_review_userId_gameId_key').on(t.userId, t.gameId),
    foreignKey({ name: 'game_review_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameReviewVote = pgTable(
  'game_review_vote',
  {
    reviewId: text().notNull(),
    userId: text().notNull(),
    helpful: boolean().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_review_vote_pkey', columns: [t.reviewId, t.userId] }),
    foreignKey({ name: 'game_review_vote_reviewId_fkey', columns: [t.reviewId], foreignColumns: [gameReview.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_review_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameGuide = pgTable(
  'game_guide',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    gameId: varchar({ length: 40 }).notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: text().notNull(),
    published: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    moderatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_guide_pkey', columns: [t.id] }),
    index('game_guide_gameId_published_updatedAt_idx').on(t.gameId, t.published, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'game_guide_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameGuideRevision = pgTable(
  'game_guide_revision',
  {
    id: text().notNull().$defaultFn(cuid),
    guideId: text().notNull(),
    body: text().notNull(),
    note: varchar({ length: 120 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_guide_revision_pkey', columns: [t.id] }),
    index('game_guide_revision_guideId_createdAt_idx').on(t.guideId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'game_guide_revision_guideId_fkey', columns: [t.guideId], foreignColumns: [gameGuide.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameStat = pgTable(
  'game_stat',
  {
    id: bigserial({ mode: 'bigint' }),
    gameId: varchar({ length: 60 }).notNull(),
    userId: text().notNull(),
    username: varchar({ length: 60 }),
    score: integer().notNull().default(0),
    progress: integer().notNull().default(0),
    plays: integer().notNull().default(1),
    meta: jsonb().$type<JsonValue>().notNull().default({}),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_stat_pkey', columns: [t.id] }),
    index('game_stat_gameId_score_idx').on(t.gameId, t.score.desc().nullsFirst()),
    uniqueIndex('game_stat_gameId_userId_key').on(t.gameId, t.userId),
    index('game_stat_userId_idx').on(t.userId),
    foreignKey({ name: 'game_stat_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gamePersonalBest = pgTable(
  'game_personal_best',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    gameId: varchar({ length: 60 }).notNull(),
    score: integer().notNull(),
    previous: integer(),
    progress: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_personal_best_pkey', columns: [t.id] }),
    index('game_personal_best_userId_gameId_createdAt_idx').on(t.userId, t.gameId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('game_personal_best_userId_gameId_score_key').on(t.userId, t.gameId, t.score),
    foreignKey({ name: 'game_personal_best_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rebarReservation = pgTable(
  'rebar_reservation',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text(),
    serviceDate: varchar({ length: 10 }).notNull(),
    seating: varchar({ length: 5 }).notNull(),
    partySize: integer().notNull(),
    name: varchar({ length: 80 }).notNull(),
    email: varchar({ length: 160 }).notNull(),
    note: varchar({ length: 500 }),
    status: varchar({ length: 16 }).notNull().default('booked'),
    cancelledAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rebar_reservation_pkey', columns: [t.id] }),
    index('rebar_reservation_serviceDate_seating_status_idx').on(t.serviceDate, t.seating, t.status),
    index('rebar_reservation_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('rebar_reservation_live_booking_key')
      .on(t.email, t.serviceDate, t.seating)
      .where(sql`((status)::text = 'booked'::text)`),
    foreignKey({ name: 'rebar_reservation_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const dunesdayPlan = pgTable(
  'dunesday_plan',
  {
    id: text().notNull().$defaultFn(cuid),
    feedId: varchar({ length: 32 }).notNull(),
    editTokenHash: varchar({ length: 64 }).notNull(),
    state: jsonb().$type<JsonValue>().notNull(),
    timeZone: varchar({ length: 64 }).notNull().default('UTC'),
    discordWebhookUrl: varchar({ length: 500 }),
    discordDaily: boolean().notNull().default(true),
    discordProgress: boolean().notNull().default(true),
    discordName: varchar({ length: 40 }),
    lastDailyPostDate: varchar({ length: 10 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'dunesday_plan_pkey', columns: [t.id] }),
    uniqueIndex('dunesday_plan_feedId_key').on(t.feedId),
    index('dunesday_plan_discordWebhookUrl_discordDaily_idx').on(t.discordWebhookUrl, t.discordDaily),
  ],
);

export const adventClaim = pgTable(
  'advent_claim',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    year: integer().notNull(),
    door: integer().notNull(),
    coins: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'advent_claim_pkey', columns: [t.id] }),
    uniqueIndex('advent_claim_userId_year_door_key').on(t.userId, t.year, t.door),
    foreignKey({ name: 'advent_claim_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const arcadeSeedRun = pgTable(
  'arcade_seed_run',
  {
    id: text().notNull().$defaultFn(cuid),
    kind: varchar({ length: 8 }).notNull(),
    gameId: varchar({ length: 48 }).notNull(),
    seedKey: varchar({ length: 64 }).notNull(),
    userId: text().notNull(),
    score: integer(),
    detail: jsonb().$type<JsonValue>(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    finishedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'arcade_seed_run_pkey', columns: [t.id] }),
    index('arcade_seed_run_kind_gameId_seedKey_score_idx').on(t.kind, t.gameId, t.seedKey, t.score.desc().nullsFirst()),
    index('arcade_seed_run_userId_idx').on(t.userId),
    uniqueIndex('arcade_seed_run_kind_gameId_seedKey_userId_key').on(t.kind, t.gameId, t.seedKey, t.userId),
    foreignKey({ name: 'arcade_seed_run_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gamePlayStatus = pgTable(
  'game_play_status',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    status: varchar({ length: 16 }).notNull(),
    finishMinutes: integer(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_play_status_pkey', columns: [t.id] }),
    index('game_play_status_gameId_status_idx').on(t.gameId, t.status),
    uniqueIndex('game_play_status_userId_gameId_key').on(t.userId, t.gameId),
    foreignKey({ name: 'game_play_status_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gamePatchNote = pgTable(
  'game_patch_note',
  {
    id: text().notNull().$defaultFn(cuid),
    gameId: varchar({ length: 64 }).notNull(),
    version: varchar({ length: 32 }).notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 1000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_patch_note_pkey', columns: [t.id] }),
    index('game_patch_note_gameId_createdAt_idx').on(t.gameId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('game_patch_note_gameId_version_key').on(t.gameId, t.version),
  ],
);

export const gameFollow = pgTable(
  'game_follow',
  {
    userId: text().notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_follow_pkey', columns: [t.userId, t.gameId] }),
    index('game_follow_gameId_idx').on(t.gameId),
    foreignKey({ name: 'game_follow_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const canvasEvent = pgTable(
  'canvas_event',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 80 }).notNull(),
    width: integer().notNull(),
    height: integer().notNull(),
    cooldownSec: integer().notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }).notNull(),
    state: bytea().notNull(),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'canvas_event_pkey', columns: [t.id] }),
    index('canvas_event_startsAt_idx').on(t.startsAt),
  ],
);

export const canvasPlacement = pgTable(
  'canvas_placement',
  {
    id: serial(),
    eventId: text().notNull(),
    userId: text().notNull(),
    x: smallint().notNull(),
    y: smallint().notNull(),
    color: smallint().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'canvas_placement_pkey', columns: [t.id] }),
    index('canvas_placement_eventId_id_idx').on(t.eventId, t.id),
    index('canvas_placement_userId_idx').on(t.userId),
    foreignKey({ name: 'canvas_placement_eventId_fkey', columns: [t.eventId], foreignColumns: [canvasEvent.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'canvas_placement_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const canvasCooldown = pgTable(
  'canvas_cooldown',
  {
    eventId: text().notNull(),
    userId: text().notNull(),
    lastPlacedAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'canvas_cooldown_pkey', columns: [t.eventId, t.userId] }),
    index('canvas_cooldown_userId_idx').on(t.userId),
    foreignKey({ name: 'canvas_cooldown_eventId_fkey', columns: [t.eventId], foreignColumns: [canvasEvent.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'canvas_cooldown_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const connectionsGrid = pgTable(
  'connections_grid',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    groups: jsonb().$type<JsonValue>().notNull(),
    playCount: integer().notNull().default(0),
    solveCount: integer().notNull().default(0),
    ratingSum: integer().notNull().default(0),
    ratingCount: integer().notNull().default(0),
    dailyDate: varchar({ length: 10 }),
    hidden: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    draft: boolean().notNull().default(false),
    publishedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'connections_grid_pkey', columns: [t.id] }),
    uniqueIndex('connections_grid_dailyDate_key').on(t.dailyDate),
    index('connections_grid_authorId_createdAt_idx').on(t.authorId, t.createdAt),
    index('connections_grid_hidden_createdAt_idx').on(t.hidden, t.createdAt),
    foreignKey({ name: 'connections_grid_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const connectionsPlay = pgTable(
  'connections_play',
  {
    id: text().notNull().$defaultFn(cuid),
    gridId: text().notNull(),
    userId: text().notNull(),
    found: jsonb().$type<JsonValue>().notNull().default([]),
    mistakes: integer().notNull().default(0),
    status: varchar({ length: 8 }).notNull().default('active'),
    rating: integer(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'connections_play_pkey', columns: [t.id] }),
    index('connections_play_userId_idx').on(t.userId),
    uniqueIndex('connections_play_gridId_userId_key').on(t.gridId, t.userId),
    foreignKey({ name: 'connections_play_gridId_fkey', columns: [t.gridId], foreignColumns: [connectionsGrid.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'connections_play_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const lightsOutBoard = pgTable(
  'lights_out_board',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    title: varchar({ length: 60 }).notNull(),
    shape: jsonb().$type<JsonValue>().notNull(),
    cells: varchar({ length: 64 }).notNull(),
    optimalMoves: integer().notNull(),
    playCount: integer().notNull().default(0),
    solveCount: integer().notNull().default(0),
    hidden: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'lights_out_board_pkey', columns: [t.id] }),
    index('lights_out_board_hidden_createdAt_idx').on(t.hidden, t.createdAt),
    index('lights_out_board_hidden_playCount_idx').on(t.hidden, t.playCount),
    index('lights_out_board_authorId_createdAt_idx').on(t.authorId, t.createdAt),
    foreignKey({ name: 'lights_out_board_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const lightsOutBoardPlay = pgTable(
  'lights_out_board_play',
  {
    id: text().notNull().$defaultFn(cuid),
    boardId: text().notNull(),
    userId: text().notNull(),
    bestMoves: integer(),
    solvedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'lights_out_board_play_pkey', columns: [t.id] }),
    index('lights_out_board_play_userId_idx').on(t.userId),
    index('lights_out_board_play_boardId_bestMoves_idx').on(t.boardId, t.bestMoves),
    uniqueIndex('lights_out_board_play_boardId_userId_key').on(t.boardId, t.userId),
    foreignKey({
      name: 'lights_out_board_play_boardId_fkey',
      columns: [t.boardId],
      foreignColumns: [lightsOutBoard.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'lights_out_board_play_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const ndwLivery = pgTable(
  'ndw_livery',
  {
    userId: text().notNull(),
    code: varchar({ length: 40 }).notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ndw_livery_pkey', columns: [t.userId] }),
    foreignKey({ name: 'ndw_livery_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gabrielsHornTableRead = pgTable(
  'gabriels_horn_table_read',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    games: integer().notNull().default(0),
    claims: integer().notNull().default(0),
    lies: integer().notNull().default(0),
    calls: integer().notNull().default(0),
    callsCorrect: integer().notNull().default(0),
    lieClaimMs: integer().notNull().default(0),
    truthClaimMs: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'gabriels_horn_table_read_pkey', columns: [t.id] }),
    uniqueIndex('gabriels_horn_table_read_userId_key').on(t.userId),
    foreignKey({ name: 'gabriels_horn_table_read_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const velumContract = pgTable(
  'velum_contract',
  {
    id: text().notNull().$defaultFn(cuid),
    pickupX: integer().notNull(),
    pickupZ: integer().notNull(),
    dropX: integer().notNull(),
    dropZ: integer().notNull(),
    creatorId: text().notNull(),
    holderId: text(),
    bestCentis: integer().notNull(),
    runs: integer().notNull().default(1),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    recordSetAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'velum_contract_pkey', columns: [t.id] }),
    index('velum_contract_recordSetAt_idx').on(t.recordSetAt.desc().nullsFirst()),
    index('velum_contract_creatorId_idx').on(t.creatorId),
    index('velum_contract_holderId_idx').on(t.holderId),
    uniqueIndex('velum_contract_pickupX_pickupZ_dropX_dropZ_key').on(t.pickupX, t.pickupZ, t.dropX, t.dropZ),
    foreignKey({ name: 'velum_contract_creatorId_fkey', columns: [t.creatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'velum_contract_holderId_fkey', columns: [t.holderId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const nightrailTrick = pgTable(
  'nightrail_trick',
  {
    id: text().notNull().$defaultFn(cuid),
    week: varchar({ length: 10 }).notNull(),
    authorId: text().notNull(),
    level: integer().notNull(),
    score: integer().notNull(),
    multiplier: doublePrecision().notNull(),
    chain: text().array(),
    votes: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'nightrail_trick_pkey', columns: [t.id] }),
    index('nightrail_trick_week_votes_idx').on(t.week, t.votes.desc().nullsFirst()),
    uniqueIndex('nightrail_trick_week_authorId_key').on(t.week, t.authorId),
    foreignKey({ name: 'nightrail_trick_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const nightrailTrickVote = pgTable(
  'nightrail_trick_vote',
  {
    trickId: text().notNull(),
    userId: text().notNull(),
    week: varchar({ length: 10 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'nightrail_trick_vote_pkey', columns: [t.trickId, t.userId] }),
    index('nightrail_trick_vote_userId_idx').on(t.userId),
    uniqueIndex('nightrail_trick_vote_week_userId_key').on(t.week, t.userId),
    foreignKey({ name: 'nightrail_trick_vote_trickId_fkey', columns: [t.trickId], foreignColumns: [nightrailTrick.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'nightrail_trick_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const electionRoom = pgTable(
  'election_room',
  {
    id: text().notNull().$defaultFn(cuid),
    code: varchar({ length: 12 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    visibility: electionRoomVisibilityEnum().notNull().default('PRIVATE'),
    ownerId: text().notNull(),
    electionDate: varchar({ length: 10 }).notNull(),
    config: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    expiresAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'election_room_pkey', columns: [t.id] }),
    uniqueIndex('election_room_code_key').on(t.code),
    index('election_room_visibility_electionDate_expiresAt_idx').on(t.visibility, t.electionDate, t.expiresAt),
    index('election_room_ownerId_createdAt_idx').on(t.ownerId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'election_room_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const electionLeague = pgTable(
  'election_league',
  {
    id: text().notNull().$defaultFn(cuid),
    code: varchar({ length: 12 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    cycle: varchar({ length: 10 }).notNull(),
    ownerId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'election_league_pkey', columns: [t.id] }),
    uniqueIndex('election_league_code_key').on(t.code),
    index('election_league_ownerId_createdAt_idx').on(t.ownerId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'election_league_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const electionLeagueMember = pgTable(
  'election_league_member',
  {
    id: text().notNull().$defaultFn(cuid),
    leagueId: text().notNull(),
    userId: text().notNull(),
    picks: jsonb().$type<JsonValue>().notNull().default({}),
    pickedAt: timestamp({ precision: 3 }),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'election_league_member_pkey', columns: [t.id] }),
    index('election_league_member_userId_joinedAt_idx').on(t.userId, t.joinedAt.desc().nullsFirst()),
    uniqueIndex('election_league_member_leagueId_userId_key').on(t.leagueId, t.userId),
    foreignKey({
      name: 'election_league_member_leagueId_fkey',
      columns: [t.leagueId],
      foreignColumns: [electionLeague.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'election_league_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
