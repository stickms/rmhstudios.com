import { sql } from 'drizzle-orm';
import {
  bigint,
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
import { cuid, type JsonValue, uuidv7 } from './columns';
import { user } from './auth';
import { buildVersion, userBuild } from './builds';
import { rMHark } from './social';

export const vibePage = pgTable(
  'vibe_page',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    prompt: text().notNull(),
    title: text(),
    description: text(),
    html: text().notNull(),
    status: text().notNull().default('ready'),
    thumbnailUrl: text(),
    thumbnailStale: boolean().notNull().default(true),
    conversationHistory: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    ownerId: text(),
    parentPageId: text(),
    parentVersionId: text(),
    kind: varchar({ length: 8 }).notNull().default('page'),
    tweakValues: jsonb().$type<JsonValue>(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'vibe_page_pkey', columns: [t.id] }),
    uniqueIndex('vibe_page_slug_key').on(t.slug),
    index('vibe_page_ownerId_createdAt_idx').on(t.ownerId, t.createdAt),
    index('vibe_page_stale_updated_idx')
      .on(t.updatedAt)
      .where(sql`("thumbnailStale" = true)`),
    foreignKey({ name: 'vibe_page_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'vibe_page_parentPageId_fkey', columns: [t.parentPageId], foreignColumns: [vibePage.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const vibePageVersion = pgTable(
  'vibe_page_version',
  {
    id: text().notNull().$defaultFn(cuid),
    pageId: text().notNull(),
    prompt: text().notNull(),
    title: text(),
    description: text(),
    html: text().notNull(),
    conversationHistory: jsonb().$type<JsonValue>().notNull(),
    project: jsonb().$type<JsonValue>(),
    tweakSpec: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'vibe_page_version_pkey', columns: [t.id] }),
    index('vibe_page_version_pageId_createdAt_idx').on(t.pageId, t.createdAt),
    foreignKey({ name: 'vibe_page_version_pageId_fkey', columns: [t.pageId], foreignColumns: [vibePage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const vibeKv = pgTable(
  'vibe_kv',
  {
    id: text().notNull().$defaultFn(uuidv7),
    pageId: text().notNull(),
    scope: varchar({ length: 8 }).notNull(),
    ownerKey: varchar({ length: 64 }).notNull().default(''),
    key: varchar({ length: 64 }).notNull(),
    value: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'vibe_kv_pkey', columns: [t.id] }),
    uniqueIndex('vibe_kv_pageId_scope_ownerKey_key_key').on(t.pageId, t.scope, t.ownerKey, t.key),
    foreignKey({ name: 'vibe_kv_pageId_fkey', columns: [t.pageId], foreignColumns: [vibePage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postVibeEmbed = pgTable(
  'post_vibe_embed',
  {
    postId: text().notNull(),
    pageId: text().notNull(),
    versionId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_vibe_embed_pkey', columns: [t.postId] }),
    index('post_vibe_embed_pageId_idx').on(t.pageId),
    foreignKey({ name: 'post_vibe_embed_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'post_vibe_embed_pageId_fkey', columns: [t.pageId], foreignColumns: [vibePage.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const discordVibeLaunch = pgTable(
  'discord_vibe_launch',
  {
    id: text().notNull().$defaultFn(uuidv7),
    channelId: varchar({ length: 32 }).notNull(),
    slug: varchar({ length: 64 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'discord_vibe_launch_pkey', columns: [t.id] }),
    index('discord_vibe_launch_channelId_createdAt_idx').on(t.channelId, t.createdAt),
  ],
);

export const computeGrant = pgTable(
  'compute_grant',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    month: varchar({ length: 7 }).notNull(),
    aiMicros: integer().notNull().default(0),
    imageGens: integer().notNull().default(0),
    librarySlots: integer().notNull().default(0),
    coinsPaid: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'compute_grant_pkey', columns: [t.id] }),
    index('compute_grant_userId_month_idx').on(t.userId, t.month),
    foreignKey({ name: 'compute_grant_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildManifestRecord = pgTable(
  'build_manifest',
  {
    id: text().notNull().$defaultFn(cuid),
    versionId: text().notNull(),
    manifest: jsonb().$type<JsonValue>().notNull(),
    needsReview: boolean().notNull().default(false),
    reviewedAt: timestamp({ precision: 3 }),
    reviewedBy: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_manifest_pkey', columns: [t.id] }),
    uniqueIndex('build_manifest_versionId_key').on(t.versionId),
    index('build_manifest_needsReview_reviewedAt_idx').on(t.needsReview, t.reviewedAt),
    foreignKey({ name: 'build_manifest_versionId_fkey', columns: [t.versionId], foreignColumns: [buildVersion.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildGrant = pgTable(
  'build_grant',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    buildId: text().notNull(),
    versionId: text().notNull(),
    capabilities: jsonb().$type<JsonValue>().notNull(),
    coinCap: integer().notNull().default(0),
    grantedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    revokedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_grant_pkey', columns: [t.id] }),
    index('build_grant_buildId_revokedAt_idx').on(t.buildId, t.revokedAt),
    uniqueIndex('build_grant_userId_versionId_key').on(t.userId, t.versionId),
    foreignKey({ name: 'build_grant_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_grant_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const botWorkerSettings = pgTable(
  'bot_worker_settings',
  {
    id: varchar({ length: 20 }).notNull().default('default'),
    targetBotCount: integer().notNull().default(20),
    createBatch: integer().notNull().default(6),
    createIntervalMin: integer().notNull().default(120),
    postRateMultiplier: doublePrecision().notNull().default(1),
    maxPostsPerTick: integer().notNull().default(5),
    tradersEnabled: boolean().notNull().default(false),
    traderSharePct: integer().notNull().default(35),
    traderPersonas: integer().notNull().default(5),
    traderPosters: integer().notNull().default(3),
    traderTierSloppyPct: integer().notNull().default(50),
    traderTierAveragePct: integer().notNull().default(35),
    traderTierSkilledPct: integer().notNull().default(15),
    traderBotOrdersPerMin: integer().notNull().default(4),
    traderMaxOpenOrders: integer().notNull().default(6),
    traderMaxPositionPct: integer().notNull().default(25),
    traderGlobalOrdersPerMin: integer().notNull().default(120),
    traderLlmCallsPerDay: integer().notNull().default(0),
    traderLlmDay: varchar({ length: 10 }),
    traderLlmCalls: integer().notNull().default(0),
    updatedById: text(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'bot_worker_settings_pkey', columns: [t.id] })],
);

export const botReaction = pgTable(
  'bot_reaction',
  {
    id: bigserial({ mode: 'bigint' }),
    botId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    refKey: varchar({ length: 200 }).notNull(),
    postId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bot_reaction_pkey', columns: [t.id] }),
    index('bot_reaction_kind_refKey_idx').on(t.kind, t.refKey),
    index('bot_reaction_createdAt_idx').on(t.createdAt),
    uniqueIndex('bot_reaction_botId_kind_refKey_key').on(t.botId, t.kind, t.refKey),
    foreignKey({ name: 'bot_reaction_botId_fkey', columns: [t.botId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const exchangeBotTrader = pgTable(
  'exchange_bot_trader',
  {
    botId: text().notNull(),
    tier: varchar({ length: 8 }).notNull(),
    liquidity: boolean().notNull().default(false),
    poster: boolean().notNull().default(false),
    persona: boolean().notNull().default(false),
    strategy: jsonb().$type<JsonValue>(),
    strategyKind: varchar({ length: 16 }),
    strategyDay: varchar({ length: 10 }),
    strategyAt: timestamp({ precision: 3 }),
    state: jsonb().$type<JsonValue>().notNull().default({}),
    nextLookAt: timestamp({ precision: 3 }),
    ordersDay: varchar({ length: 10 }),
    ordersToday: integer().notNull().default(0),
    equity: varchar({ length: 32 }),
    lastPostAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'exchange_bot_trader_pkey', columns: [t.botId] }),
    foreignKey({ name: 'exchange_bot_trader_botId_fkey', columns: [t.botId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const botQueuedPost = pgTable(
  'bot_queued_post',
  {
    id: bigserial({ mode: 'bigint' }),
    botId: text().notNull(),
    content: text().notNull(),
    imagePrompt: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    publishedPostId: text(),
    publishedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bot_queued_post_pkey', columns: [t.id] }),
    index('bot_queued_post_botId_publishedAt_createdAt_idx').on(t.botId, t.publishedAt, t.createdAt),
    index('bot_queued_post_expiresAt_idx').on(t.expiresAt),
    foreignKey({ name: 'bot_queued_post_botId_fkey', columns: [t.botId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const botQueuedComment = pgTable(
  'bot_queued_comment',
  {
    id: bigserial({ mode: 'bigint' }),
    queuedPostId: bigint({ mode: 'bigint' }).notNull(),
    botId: text().notNull(),
    parentId: bigint({ mode: 'bigint' }),
    content: text().notNull(),
    delayMs: integer().notNull(),
    publishAt: timestamp({ precision: 3 }),
    publishedCommentId: text(),
    discardedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bot_queued_comment_pkey', columns: [t.id] }),
    index('bot_queued_comment_publishAt_idx').on(t.publishAt),
    index('bot_queued_comment_queuedPostId_idx').on(t.queuedPostId),
    index('bot_queued_comment_parentId_idx').on(t.parentId),
    foreignKey({
      name: 'bot_queued_comment_queuedPostId_fkey',
      columns: [t.queuedPostId],
      foreignColumns: [botQueuedPost.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'bot_queued_comment_botId_fkey', columns: [t.botId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'bot_queued_comment_parentId_fkey',
      columns: [t.parentId],
      foreignColumns: [botQueuedComment.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
