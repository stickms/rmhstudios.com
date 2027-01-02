import { sql } from 'drizzle-orm';
import {
  bigserial,
  boolean,
  char,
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
  uuid,
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid, type JsonValue, tsvector } from './columns';
import { user } from './auth';

export const song = pgTable(
  'Song',
  {
    id: text().notNull().$defaultFn(cuid),
    title: text().notNull(),
    artist: text().notNull(),
    artistKey: varchar({ length: 200 }),
    album: text(),
    description: text(),
    duration: doublePrecision().notNull(),
    bpm: doublePrecision(),
    genre: varchar({ length: 32 }),
    tags: text().array().notNull().default([]),
    audioUrl: text().notNull(),
    coverUrl: text(),
    fileSizeBytes: integer(),
    contentHash: text(),
    analysisData: jsonb().$type<JsonValue>(),
    previewStart: doublePrecision(),
    analysisState: varchar({ length: 16 }).notNull().default('ready'),
    densityStrip: jsonb().$type<JsonValue>(),
    uploadedBy: text().notNull(),
    isPublic: boolean().notNull().default(true),
    plays: integer().notNull().default(0),
    takenDownAt: timestamp({ precision: 3 }),
    takedownReason: varchar({ length: 500 }),
    archivedAt: timestamp({ precision: 3 }),
    chartRating: doublePrecision(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    searchVector: tsvector().generatedAlwaysAs(
      sql`(((setweight(to_tsvector('simple'::regconfig, COALESCE(title, ''::text)), 'A'::"char") || setweight(to_tsvector('simple'::regconfig, COALESCE(artist, ''::text)), 'B'::"char")) || setweight(to_tsvector('simple'::regconfig, COALESCE(album, ''::text)), 'C'::"char")) || setweight(to_tsvector('simple'::regconfig, COALESCE(description, ''::text)), 'D'::"char"))`,
    ),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'Song_pkey', columns: [t.id] }),
    index('Song_title_idx').on(t.title),
    index('Song_artist_idx').on(t.artist),
    index('Song_isPublic_createdAt_idx').on(t.isPublic, t.createdAt.desc().nullsFirst()),
    index('Song_isPublic_chartRating_idx').on(t.isPublic, t.chartRating.desc().nullsFirst()),
    index('Song_artistKey_createdAt_idx').on(t.artistKey, t.createdAt.desc().nullsFirst()),
    index('Song_searchVector_idx').using('gin', t.searchVector),
    index('Song_isPublic_genre_createdAt_idx').on(t.isPublic, t.genre, t.createdAt.desc().nullsFirst()),
    index('Song_tags_idx').using('gin', t.tags),
    uniqueIndex('Song_uploadedBy_contentHash_key').on(t.uploadedBy, t.contentHash),
    index('Song_title_trgm_idx').using('gin', t.title.op('gin_trgm_ops')),
    index('Song_artist_trgm_idx').using('gin', t.artist.op('gin_trgm_ops')),
    foreignKey({ name: 'Song_uploadedBy_fkey', columns: [t.uploadedBy], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const chartReview = pgTable(
  'chart_review',
  {
    chartId: uuid().notNull(),
    userId: text().notNull(),
    fit: integer().notNull(),
    fun: integer().notNull(),
    body: varchar({ length: 2000 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'chart_review_pkey', columns: [t.chartId, t.userId] }),
    index('chart_review_chartId_createdAt_idx').on(t.chartId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'chart_review_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'chart_review_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const songLike = pgTable(
  'SongLike',
  {
    id: text().notNull().$defaultFn(cuid),
    songId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'SongLike_pkey', columns: [t.id] }),
    uniqueIndex('SongLike_songId_userId_key').on(t.songId, t.userId),
    index('SongLike_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'SongLike_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'SongLike_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const songComment = pgTable(
  'SongComment',
  {
    id: text().notNull().$defaultFn(cuid),
    songId: text().notNull(),
    userId: text().notNull(),
    content: text().notNull(),
    atSeconds: doublePrecision(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    aiSeverity: varchar({ length: 16 }),
    aiCategories: text().array().notNull().default([]),
    aiRationale: varchar({ length: 200 }),
    aiTriagedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'SongComment_pkey', columns: [t.id] }),
    index('SongComment_songId_createdAt_idx').on(t.songId, t.createdAt.desc().nullsFirst()),
    index('SongComment_aiSeverity_createdAt_idx').on(t.aiSeverity, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'SongComment_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'SongComment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const songLeaderboard = pgTable(
  'SongLeaderboard',
  {
    id: text().notNull().$defaultFn(cuid),
    songId: text().notNull(),
    userId: text().notNull(),
    chartId: uuid(),
    chartHash: char({ length: 64 }),
    difficulty: varchar({ length: 16 }).notNull().default('normal'),
    modPool: varchar({ length: 16 }).notNull().default('none'),
    score: integer().notNull(),
    maxCombo: integer().notNull(),
    accuracy: doublePrecision(),
    speedMod: doublePrecision().notNull().default(1),
    modifiers: jsonb().$type<JsonValue>(),
    cleared: boolean().notNull().default(true),
    isFullCombo: boolean().notNull().default(false),
    isPerfect: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'SongLeaderboard_pkey', columns: [t.id] }),
    index('SongLeaderboard_songId_difficulty_modPool_score_idx').on(
      t.songId,
      t.difficulty,
      t.modPool,
      t.score.desc().nullsFirst(),
    ),
    index('SongLeaderboard_songId_score_idx').on(t.songId, t.score.desc().nullsFirst()),
    index('SongLeaderboard_userId_score_idx').on(t.userId, t.score.desc().nullsFirst()),
    index('SongLeaderboard_chartId_score_idx').on(t.chartId, t.score.desc().nullsFirst()),
    uniqueIndex('SongLeaderboard_songId_difficulty_modPool_userId_key').on(t.songId, t.difficulty, t.modPool, t.userId),
    foreignKey({ name: 'SongLeaderboard_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'SongLeaderboard_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'SongLeaderboard_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sliceRun = pgTable(
  'slice_run',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    songId: text().notNull(),
    chartId: uuid(),
    chartHash: char({ length: 64 }),
    score: integer().notNull(),
    accuracy: doublePrecision().notNull(),
    maxCombo: integer().notNull(),
    notesResolved: integer(),
    difficulty: varchar({ length: 16 }).notNull(),
    modPool: varchar({ length: 16 }).notNull(),
    modifiers: jsonb().$type<JsonValue>().notNull(),
    multiplayer: boolean().notNull().default(false),
    cleared: boolean().notNull().default(true),
    isFullCombo: boolean().notNull().default(false),
    isPerfect: boolean().notNull().default(false),
    timingCount: integer(),
    timingMeanMs: doublePrecision(),
    timingSdMs: doublePrecision(),
    suspicion: doublePrecision(),
    suspicions: text().array().default([]),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'slice_run_pkey', columns: [t.id] }),
    index('slice_run_userId_chartId_createdAt_idx').on(t.userId, t.chartId, t.createdAt.desc().nullsFirst()),
    index('slice_run_chartId_createdAt_idx').on(t.chartId, t.createdAt.desc().nullsFirst()),
    index('slice_run_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('slice_run_songId_createdAt_idx').on(t.songId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'slice_run_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'slice_run_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'slice_run_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const songPlay = pgTable(
  'SongPlay',
  {
    id: text().notNull().$defaultFn(cuid),
    songId: text().notNull(),
    userId: text().notNull(),
    count: integer().notNull().default(1),
    lastPlayedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'SongPlay_pkey', columns: [t.id] }),
    index('SongPlay_userId_idx').on(t.userId),
    uniqueIndex('SongPlay_songId_userId_key').on(t.songId, t.userId),
    foreignKey({ name: 'SongPlay_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'SongPlay_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chart = pgTable(
  'Chart',
  {
    id: uuid()
      .notNull()
      .default(sql`gen_random_uuid()`),
    songId: text().notNull(),
    authorId: text().notNull(),
    difficulty: varchar({ length: 16 }).notNull(),
    keys: integer().notNull().default(2),
    name: varchar({ length: 64 }).notNull(),
    notes: jsonb().$type<JsonValue>().notNull(),
    timingPoints: jsonb().$type<JsonValue>(),
    svPoints: jsonb().$type<JsonValue>(),
    chartHash: char({ length: 64 }).notNull(),
    rating: doublePrecision(),
    ratingVersion: integer(),
    ratedAt: timestamp({ precision: 3 }),
    status: varchar({ length: 16 }).notNull().default('draft'),
    rankStatus: varchar({ length: 16 }).notNull().default('unranked'),
    rankStatusAt: timestamp({ precision: 3 }),
    rankStatusBy: text(),
    isGenerated: boolean().notNull().default(true),
    generatorVersion: integer(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'Chart_pkey', columns: [t.id] }),
    index('Chart_songId_status_idx').on(t.songId, t.status),
    index('Chart_authorId_updatedAt_idx').on(t.authorId, t.updatedAt.desc().nullsFirst()),
    index('Chart_rankStatus_rating_idx').on(t.rankStatus, t.rating),
    index('Chart_rating_idx').on(t.rating.desc().nullsFirst()),
    index('Chart_ratingVersion_idx').on(t.ratingVersion),
    uniqueIndex('Chart_songId_authorId_difficulty_keys_name_key').on(
      t.songId,
      t.authorId,
      t.difficulty,
      t.keys,
      t.name,
    ),
    foreignKey({ name: 'Chart_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'Chart_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('restrict')
      .onUpdate('cascade'),
  ],
);

export const sliceNoteStat = pgTable(
  'slice_note_stat',
  {
    chartId: uuid().notNull(),
    noteMs: integer().notNull(),
    chartHash: char({ length: 64 }).notNull(),
    attempts: integer().notNull().default(0),
    misses: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'slice_note_stat_pkey', columns: [t.chartId, t.chartHash, t.noteMs] }),
    foreignKey({ name: 'slice_note_stat_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chartPack = pgTable(
  'ChartPack',
  {
    id: uuid()
      .notNull()
      .default(sql`gen_random_uuid()`),
    curatorId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    description: varchar({ length: 2000 }),
    coverUrl: text(),
    kind: varchar({ length: 16 }).notNull().default('pack'),
    isPublic: boolean().notNull().default(false),
    artistKey: varchar({ length: 200 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ChartPack_pkey', columns: [t.id] }),
    index('ChartPack_isPublic_createdAt_idx').on(t.isPublic, t.createdAt.desc().nullsFirst()),
    index('ChartPack_curatorId_updatedAt_idx').on(t.curatorId, t.updatedAt.desc().nullsFirst()),
    index('ChartPack_artistKey_idx').on(t.artistKey),
    foreignKey({ name: 'ChartPack_curatorId_fkey', columns: [t.curatorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chartPackItem = pgTable(
  'ChartPackItem',
  {
    packId: uuid().notNull(),
    songId: text().notNull(),
    chartId: uuid(),
    position: integer().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ChartPackItem_pkey', columns: [t.packId, t.songId] }),
    index('ChartPackItem_packId_position_idx').on(t.packId, t.position),
    index('ChartPackItem_songId_idx').on(t.songId),
    foreignKey({ name: 'ChartPackItem_packId_fkey', columns: [t.packId], foreignColumns: [chartPack.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ChartPackItem_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ChartPackItem_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const sliceDailyEntry = pgTable(
  'slice_daily_entry',
  {
    id: bigserial({ mode: 'bigint' }),
    dayKey: varchar({ length: 10 }).notNull(),
    userId: text().notNull(),
    songId: text().notNull(),
    chartId: uuid(),
    score: integer().notNull(),
    accuracy: doublePrecision().notNull(),
    maxCombo: integer().notNull(),
    cleared: boolean().notNull().default(true),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'slice_daily_entry_pkey', columns: [t.id] }),
    index('slice_daily_entry_dayKey_score_idx').on(t.dayKey, t.score.desc().nullsFirst()),
    index('slice_daily_entry_userId_idx').on(t.userId),
    uniqueIndex('slice_daily_entry_dayKey_userId_key').on(t.dayKey, t.userId),
    index('slice_daily_entry_songId_idx').on(t.songId),
    foreignKey({ name: 'slice_daily_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'slice_daily_entry_songId_fkey', columns: [t.songId], foreignColumns: [song.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sliceSetlist = pgTable(
  'slice_setlist',
  {
    id: uuid()
      .notNull()
      .default(sql`gen_random_uuid()`),
    ownerId: text().notNull(),
    name: varchar({ length: 80 }).notNull(),
    description: varchar({ length: 300 }),
    isPublic: boolean().notNull().default(false),
    songIds: text().array(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'slice_setlist_pkey', columns: [t.id] }),
    index('slice_setlist_ownerId_createdAt_idx').on(t.ownerId, t.createdAt.desc().nullsFirst()),
    index('slice_setlist_isPublic_createdAt_idx').on(t.isPublic, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'slice_setlist_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const chartRevision = pgTable(
  'ChartRevision',
  {
    id: bigserial({ mode: 'bigint' }),
    chartId: uuid().notNull(),
    notes: jsonb().$type<JsonValue>().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    label: varchar({ length: 120 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ChartRevision_pkey', columns: [t.id] }),
    index('ChartRevision_chartId_createdAt_idx').on(t.chartId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'ChartRevision_chartId_fkey', columns: [t.chartId], foreignColumns: [chart.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
