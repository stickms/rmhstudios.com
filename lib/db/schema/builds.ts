import { sql } from 'drizzle-orm';
import {
  boolean,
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
import { rMHark } from './social';

export const buildVisibilityEnum = pgEnum('BuildVisibility', ['PUBLIC', 'UNLISTED', 'PRIVATE']);

export type BuildVisibility = (typeof buildVisibilityEnum.enumValues)[number];

export const rmhCodeToken = pgTable(
  'rmhcode_token',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    token: text().notNull(),
    name: varchar({ length: 100 }),
    lastUsedAt: timestamp({ precision: 3 }),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    revokedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhcode_token_pkey', columns: [t.id] }),
    uniqueIndex('rmhcode_token_token_key').on(t.token),
    index('rmhcode_token_userId_idx').on(t.userId),
    foreignKey({ name: 'rmhcode_token_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userBuild = pgTable(
  'user_build',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    slug: text().notNull(),
    title: varchar({ length: 100 }).notNull(),
    description: varchar({ length: 500 }).notNull(),
    readme: text(),
    repoUrl: varchar({ length: 500 }),
    demoUrl: varchar({ length: 500 }),
    thumbnailUrl: varchar({ length: 500 }),
    thumbnailAlt: varchar({ length: 500 }),
    visibility: buildVisibilityEnum().notNull().default('PUBLIC'),
    featured: boolean().notNull().default(false),
    isCurated: boolean().notNull().default(false),
    position: integer().notNull().default(0),
    technologies: jsonb().$type<JsonValue>().notNull().default([]),
    price: integer(),
    gameId: varchar({ length: 64 }),
    likeCount: integer().notNull().default(0),
    commentCount: integer().notNull().default(0),
    viewCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    publishedAt: timestamp({ precision: 3 }),
    categoryId: text(),
    commentsLocked: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_build_pkey', columns: [t.id] }),
    uniqueIndex('user_build_slug_key').on(t.slug),
    index('user_build_userId_idx').on(t.userId),
    index('user_build_visibility_publishedAt_idx').on(t.visibility, t.publishedAt.desc().nullsFirst()),
    index('user_build_gameId_visibility_publishedAt_idx').on(t.gameId, t.visibility, t.publishedAt.desc().nullsFirst()),
    index('user_build_title_trgm_idx').using('gin', sql`rmh_search_norm(title::text) gin_trgm_ops`),
    index('user_build_description_trgm_idx').using('gin', sql`rmh_search_norm(description::text) gin_trgm_ops`),
    index('user_build_categoryId_visibility_idx').on(t.categoryId, t.visibility),
    foreignKey({ name: 'user_build_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'user_build_categoryId_fkey', columns: [t.categoryId], foreignColumns: [buildCategory.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const buildScreenshot = pgTable(
  'build_screenshot',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    url: varchar({ length: 500 }).notNull(),
    width: integer().notNull(),
    height: integer().notNull(),
    description: varchar({ length: 500 }).notNull(),
    position: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_screenshot_pkey', columns: [t.id] }),
    index('build_screenshot_buildId_position_idx').on(t.buildId, t.position),
    foreignKey({ name: 'build_screenshot_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildUnlock = pgTable(
  'build_unlock',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    buildId: text().notNull(),
    pricePaid: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_unlock_pkey', columns: [t.id] }),
    index('build_unlock_buildId_createdAt_idx').on(t.buildId, t.createdAt),
    uniqueIndex('build_unlock_userId_buildId_key').on(t.userId, t.buildId),
    foreignKey({ name: 'build_unlock_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_unlock_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildVersion = pgTable(
  'build_version',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    version: varchar({ length: 20 }).notNull(),
    changelog: text(),
    commitHash: varchar({ length: 40 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_version_pkey', columns: [t.id] }),
    index('build_version_buildId_createdAt_idx').on(t.buildId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('build_version_buildId_version_key').on(t.buildId, t.version),
    foreignKey({ name: 'build_version_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildCategory = pgTable(
  'build_category',
  {
    id: text().notNull().$defaultFn(cuid),
    name: varchar({ length: 50 }).notNull(),
    slug: varchar({ length: 50 }).notNull(),
    description: varchar({ length: 200 }),
    iconName: varchar({ length: 50 }),
    color: varchar({ length: 50 }),
    position: integer().notNull().default(0),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_category_pkey', columns: [t.id] }),
    uniqueIndex('build_category_name_key').on(t.name),
    uniqueIndex('build_category_slug_key').on(t.slug),
  ],
);

export const buildTag = pgTable(
  'build_tag',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    name: varchar({ length: 30 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_tag_pkey', columns: [t.id] }),
    index('build_tag_name_idx').on(t.name),
    uniqueIndex('build_tag_buildId_name_key').on(t.buildId, t.name),
    foreignKey({ name: 'build_tag_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildLike = pgTable(
  'build_like',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_like_pkey', columns: [t.id] }),
    index('build_like_buildId_createdAt_idx').on(t.buildId, t.createdAt),
    uniqueIndex('build_like_buildId_userId_key').on(t.buildId, t.userId),
    foreignKey({ name: 'build_like_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_like_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildComment = pgTable(
  'build_comment',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    userId: text().notNull(),
    content: varchar({ length: 2000 }).notNull(),
    parentId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    editedAt: timestamp({ precision: 3 }),
    deletedAt: timestamp({ precision: 3 }),
    deletedBy: varchar({ length: 12 }),
    hiddenAt: timestamp({ precision: 3 }),
    hiddenById: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_comment_pkey', columns: [t.id] }),
    index('build_comment_buildId_createdAt_idx').on(t.buildId, t.createdAt.desc().nullsFirst()),
    index('build_comment_userId_idx').on(t.userId),
    index('build_comment_parentId_createdAt_idx').on(t.parentId, t.createdAt),
    foreignKey({ name: 'build_comment_parentId_fkey', columns: [t.parentId], foreignColumns: [buildComment.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_comment_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_comment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_comment_hiddenById_fkey', columns: [t.hiddenById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const buildView = pgTable(
  'build_view',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    userId: text(),
    ipHash: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_view_pkey', columns: [t.id] }),
    index('build_view_buildId_createdAt_idx').on(t.buildId, t.createdAt),
    uniqueIndex('build_view_buildId_userId_key').on(t.buildId, t.userId),
    uniqueIndex('build_view_buildId_ipHash_key').on(t.buildId, t.ipHash),
    index('build_view_userId_idx').on(t.userId),
    foreignKey({ name: 'build_view_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_view_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const devRecipe = pgTable(
  'dev_recipe',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 80 }).notNull(),
    trigger: varchar({ length: 24 }).notNull(),
    triggerConfig: jsonb().$type<JsonValue>().notNull().default({}),
    action: varchar({ length: 24 }).notNull(),
    actionConfig: jsonb().$type<JsonValue>().notNull().default({}),
    enabled: boolean().notNull().default(true),
    lastCheckedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastFiredAt: timestamp({ precision: 3 }),
    fireCount: integer().notNull().default(0),
    lastError: varchar({ length: 200 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'dev_recipe_pkey', columns: [t.id] }),
    index('dev_recipe_userId_trigger_idx').on(t.userId, t.trigger),
    index('dev_recipe_enabled_trigger_lastCheckedAt_idx').on(t.enabled, t.trigger, t.lastCheckedAt),
    foreignKey({ name: 'dev_recipe_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const postCodeEmbed = pgTable(
  'post_code_embed',
  {
    postId: text().notNull(),
    html: varchar({ length: 10000 }).notNull(),
    css: varchar({ length: 10000 }).notNull(),
    js: varchar({ length: 10000 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'post_code_embed_pkey', columns: [t.postId] }),
    foreignKey({ name: 'post_code_embed_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const buildIssue = pgTable(
  'build_issue',
  {
    id: text().notNull().$defaultFn(cuid),
    buildId: text().notNull(),
    reporterId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: varchar({ length: 4000 }).notNull(),
    steps: varchar({ length: 2000 }),
    versionId: text(),
    platform: varchar({ length: 10 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('open'),
    fixedInId: text(),
    wontFixReason: varchar({ length: 200 }),
    duplicateOfId: text(),
    hiddenAt: timestamp({ precision: 3 }),
    voteCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    statusChangedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_issue_pkey', columns: [t.id] }),
    index('build_issue_buildId_status_createdAt_idx').on(t.buildId, t.status, t.createdAt),
    index('build_issue_reporterId_createdAt_idx').on(t.reporterId, t.createdAt),
    foreignKey({ name: 'build_issue_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_issue_reporterId_fkey', columns: [t.reporterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_issue_versionId_fkey', columns: [t.versionId], foreignColumns: [buildVersion.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_issue_fixedInId_fkey', columns: [t.fixedInId], foreignColumns: [buildVersion.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_issue_duplicateOfId_fkey', columns: [t.duplicateOfId], foreignColumns: [buildIssue.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const buildIssueVote = pgTable(
  'build_issue_vote',
  {
    issueId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'build_issue_vote_pkey', columns: [t.issueId, t.userId] }),
    index('build_issue_vote_userId_idx').on(t.userId),
    foreignKey({ name: 'build_issue_vote_issueId_fkey', columns: [t.issueId], foreignColumns: [buildIssue.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'build_issue_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
