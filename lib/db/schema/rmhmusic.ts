import { sql } from 'drizzle-orm';
import {
  bigserial,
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

export const musicLearnProfile = pgTable(
  'music_learn_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    instrument: text().notNull().default('piano'),
    input: text().notNull().default('screen'),
    latencyMs: integer().notNull().default(0),
    dailyGoal: integer().notNull().default(1),
    sound: varchar({ length: 16 }),
    voiceRange: varchar({ length: 16 }),
    practiceMode: varchar({ length: 8 }).notNull().default('learning'),
    micGain: doublePrecision().notNull().default(1),
    micAuto: boolean().notNull().default(true),
    micGate: doublePrecision().notNull().default(0.01),
    micHum: varchar({ length: 3 }).notNull().default('off'),
    retention: doublePrecision().notNull().default(0.9),
    newPerDay: integer().notNull().default(10),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_learn_profile_pkey', columns: [t.id] }),
    uniqueIndex('music_learn_profile_userId_key').on(t.userId),
    foreignKey({ name: 'music_learn_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicLearnLessonProgress = pgTable(
  'music_learn_lesson_progress',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    lessonId: text().notNull(),
    stars: integer().notNull().default(0),
    bestScore: integer().notNull().default(0),
    completedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_learn_lesson_progress_pkey', columns: [t.id] }),
    uniqueIndex('music_learn_lesson_progress_userId_lessonId_key').on(t.userId, t.lessonId),
    foreignKey({ name: 'music_learn_lesson_progress_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicLearnCard = pgTable(
  'music_learn_card',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    cardId: varchar({ length: 64 }).notNull(),
    due: timestamp({ precision: 3 }).notNull(),
    stability: doublePrecision().notNull().default(0),
    difficulty: doublePrecision().notNull().default(5),
    reps: integer().notNull().default(0),
    lapses: integer().notNull().default(0),
    lastReviewAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_learn_card_pkey', columns: [t.id] }),
    uniqueIndex('music_learn_card_userId_cardId_key').on(t.userId, t.cardId),
    foreignKey({ name: 'music_learn_card_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicSprintBest = pgTable(
  'music_sprint_best',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    level: varchar({ length: 16 }).notNull(),
    bestScore: integer().notNull().default(0),
    bestAvgMs: integer(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_sprint_best_pkey', columns: [t.id] }),
    uniqueIndex('music_sprint_best_userId_level_key').on(t.userId, t.level),
    foreignKey({ name: 'music_sprint_best_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicSprintDaily = pgTable(
  'music_sprint_daily',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    date: varchar({ length: 10 }).notNull(),
    score: integer(),
    avgMs: integer(),
    played: integer(),
    skipped: integer(),
    results: jsonb().$type<JsonValue>(),
    scoredAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    ranked: boolean().notNull().default(false),
    unrankedReason: varchar({ length: 16 }),
    hiddenAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_sprint_daily_pkey', columns: [t.id] }),
    index('music_sprint_daily_date_ranked_score_avgMs_idx').on(t.date, t.ranked, t.score.desc().nullsFirst(), t.avgMs),
    uniqueIndex('music_sprint_daily_userId_date_key').on(t.userId, t.date),
    foreignKey({ name: 'music_sprint_daily_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicSongBest = pgTable(
  'music_song_best',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    songId: varchar({ length: 64 }).notNull(),
    mode: varchar({ length: 8 }).notNull(),
    bestScore: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_song_best_pkey', columns: [t.id] }),
    uniqueIndex('music_song_best_userId_songId_mode_key').on(t.userId, t.songId, t.mode),
    foreignKey({ name: 'music_song_best_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicSocial = pgTable(
  'music_social',
  {
    userId: text().notNull(),
    board: boolean().notNull().default(false),
    friends: boolean().notNull().default(false),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_social_pkey', columns: [t.userId] }),
    foreignKey({ name: 'music_social_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicShare = pgTable(
  'music_share',
  {
    id: text().notNull().$defaultFn(cuid),
    token: varchar({ length: 32 }).notNull(),
    userId: text().notNull(),
    kind: varchar({ length: 8 }).notNull(),
    subject: varchar({ length: 80 }).notNull(),
    rowId: varchar({ length: 32 }).notNull(),
    payload: jsonb().$type<JsonValue>().notNull(),
    showName: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    stoppedAt: timestamp({ precision: 3 }),
    hiddenAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_share_pkey', columns: [t.id] }),
    uniqueIndex('music_share_token_key').on(t.token),
    index('music_share_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('music_share_expiresAt_idx').on(t.expiresAt),
    foreignKey({ name: 'music_share_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicPracticeEntry = pgTable(
  'music_practice_entry',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    kind: varchar({ length: 8 }).notNull(),
    refId: varchar({ length: 80 }).notNull(),
    mode: varchar({ length: 8 }),
    score: integer(),
    durationMs: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_practice_entry_pkey', columns: [t.id] }),
    index('music_practice_entry_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('music_practice_entry_userId_kind_refId_createdAt_idx').on(t.userId, t.kind, t.refId, t.createdAt),
    foreignKey({ name: 'music_practice_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicSong = pgTable(
  'music_song',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    composer: varchar({ length: 120 }).notNull().default(''),
    instrument: varchar({ length: 16 }).notNull().default('guitar'),
    tags: text().array(),
    visibility: varchar({ length: 8 }).notNull().default('private'),
    score: jsonb().$type<JsonValue>().notNull(),
    bytes: integer().notNull(),
    source: varchar({ length: 8 }).notNull().default('editor'),
    hidden: boolean().notNull().default(false),
    autoHiddenAt: timestamp({ precision: 3 }),
    reportCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_song_pkey', columns: [t.id] }),
    index('music_song_ownerId_updatedAt_idx').on(t.ownerId, t.updatedAt.desc().nullsFirst()),
    index('music_song_visibility_hidden_updatedAt_idx').on(t.visibility, t.hidden, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'music_song_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicFolder = pgTable(
  'music_folder',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    name: varchar({ length: 80 }).notNull(),
    parentId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_folder_pkey', columns: [t.id] }),
    index('music_folder_ownerId_parentId_idx').on(t.ownerId, t.parentId),
    foreignKey({ name: 'music_folder_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'music_folder_parentId_fkey', columns: [t.parentId], foreignColumns: [musicFolder.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const musicFolderSong = pgTable(
  'music_folder_song',
  {
    folderId: text().notNull(),
    songId: text().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'music_folder_song_pkey', columns: [t.folderId, t.songId] }),
    index('music_folder_song_songId_idx').on(t.songId),
    foreignKey({ name: 'music_folder_song_folderId_fkey', columns: [t.folderId], foreignColumns: [musicFolder.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'music_folder_song_songId_fkey', columns: [t.songId], foreignColumns: [musicSong.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
