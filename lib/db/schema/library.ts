import { sql } from 'drizzle-orm';
import {
  bigserial,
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

export const newsStatusEnum = pgEnum('NewsStatus', ['STAGING', 'PUBLISHED']);

export type NewsStatus = (typeof newsStatusEnum.enumValues)[number];

export const newsOriginEnum = pgEnum('NewsOrigin', ['EDITORIAL', 'WIRE']);

export type NewsOrigin = (typeof newsOriginEnum.enumValues)[number];

export const mediaStatusEnum = pgEnum('MediaStatus', ['PENDING', 'ATTACHED']);

export type MediaStatus = (typeof mediaStatusEnum.enumValues)[number];

export const readingDocKindEnum = pgEnum('ReadingDocKind', ['library', 'blog', 'news']);

export type ReadingDocKind = (typeof readingDocKindEnum.enumValues)[number];

export const readingGoalUnitEnum = pgEnum('ReadingGoalUnit', ['books', 'pages']);

export type ReadingGoalUnit = (typeof readingGoalUnitEnum.enumValues)[number];

export const readingShelfEnum = pgEnum('ReadingShelf', ['want', 'reading', 'read']);

export type ReadingShelf = (typeof readingShelfEnum.enumValues)[number];

export const blogPost = pgTable(
  'blog_post',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: text().notNull(),
    date: text().notNull(),
    description: text().notNull(),
    image: text(),
    tags: text().array(),
    content: text().notNull(),
    announcement: boolean().notNull().default(false),
    business: varchar({ length: 40 }).notNull().default('rmh-studios'),
    announcedAt: timestamp({ precision: 3 }),
    announcementExpiresAt: timestamp({ precision: 3 }),
    announcementEmailedAt: timestamp({ precision: 3 }),
    announcementNoEmail: boolean().notNull().default(false),
    announcementPostId: text(),
    newsroomOnly: boolean().notNull().default(false),
    status: varchar({ length: 12 }).notNull().default('published'),
    publishAt: timestamp({ precision: 3 }),
    publishedAt: timestamp({ precision: 3 }).default(sql`CURRENT_TIMESTAMP`),
    updatedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'blog_post_pkey', columns: [t.id] }),
    uniqueIndex('blog_post_slug_key').on(t.slug),
    index('blog_post_date_idx').on(t.date.desc().nullsFirst()),
    index('blog_post_status_publishedAt_idx').on(t.status, t.publishedAt.desc().nullsFirst()),
    index('blog_post_announcement_announcedAt_idx').on(t.announcement, t.announcedAt.desc().nullsFirst()),
    index('blog_post_title_trgm_idx').using('gin', sql`rmh_search_norm(title) gin_trgm_ops`),
    index('blog_post_description_trgm_idx').using('gin', sql`rmh_search_norm(description) gin_trgm_ops`),
  ],
);

export const blogPostRevision = pgTable(
  'blog_post_revision',
  {
    id: bigserial({ mode: 'bigint' }),
    postId: text().notNull(),
    authorId: text(),
    title: text().notNull(),
    description: text().notNull(),
    tags: text().array(),
    content: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'blog_post_revision_pkey', columns: [t.id] }),
    index('blog_post_revision_postId_createdAt_idx').on(t.postId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'blog_post_revision_postId_fkey', columns: [t.postId], foreignColumns: [blogPost.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const blogAnnouncementSeen = pgTable(
  'blog_announcement_seen',
  {
    userId: text().notNull(),
    postId: text().notNull(),
    seenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'blog_announcement_seen_pkey', columns: [t.userId, t.postId] }),
    index('blog_announcement_seen_postId_idx').on(t.postId),
    foreignKey({ name: 'blog_announcement_seen_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'blog_announcement_seen_postId_fkey', columns: [t.postId], foreignColumns: [blogPost.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const blogComment = pgTable(
  'blog_comment',
  {
    id: text().notNull().$defaultFn(cuid),
    postId: text().notNull(),
    userId: text().notNull(),
    content: varchar({ length: 2000 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    deletedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'blog_comment_pkey', columns: [t.id] }),
    index('blog_comment_postId_createdAt_idx').on(t.postId, t.createdAt),
    foreignKey({ name: 'blog_comment_postId_fkey', columns: [t.postId], foreignColumns: [blogPost.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'blog_comment_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const newsArticle = pgTable(
  'news_article',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: text().notNull(),
    date: text().notNull(),
    description: text().notNull(),
    content: text().notNull(),
    category: text().notNull(),
    tags: text().array(),
    featured: boolean().notNull().default(false),
    sourceTitle: text().notNull(),
    sourceUrl: text().notNull(),
    sourcePublisher: text().notNull(),
    sourceDate: text(),
    image: text(),
    discordMessageId: text(),
    status: newsStatusEnum().notNull().default('PUBLISHED'),
    origin: newsOriginEnum().notNull().default('EDITORIAL'),
    feedId: text(),
    publishedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    summary: text(),
    summarizedAt: timestamp({ precision: 3 }),
    postId: varchar({ length: 64 }),
    featuredAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'news_article_pkey', columns: [t.id] }),
    uniqueIndex('news_article_slug_key').on(t.slug),
    uniqueIndex('news_article_postId_key').on(t.postId),
    index('news_article_status_date_idx').on(t.status, t.date.desc().nullsFirst()),
    index('news_article_status_publishedAt_idx').on(t.status, t.publishedAt.desc().nullsFirst()),
    index('news_article_status_category_publishedAt_idx').on(t.status, t.category, t.publishedAt.desc().nullsFirst()),
    index('news_article_category_idx').on(t.category),
    index('news_article_sourceUrl_idx').on(t.sourceUrl),
    index('news_article_featuredAt_idx').on(t.featuredAt.desc().nullsFirst()),
    index('news_article_description_trgm_idx').using('gin', sql`rmh_search_norm(description) gin_trgm_ops`),
    index('news_article_title_trgm_idx').using('gin', sql`rmh_search_norm(title) gin_trgm_ops`),
  ],
);

export const media = pgTable(
  'Media',
  {
    id: text().notNull(),
    userId: text().notNull(),
    key: text().notNull(),
    url: text().notNull(),
    contentType: text().notNull(),
    bytes: integer().notNull(),
    status: mediaStatusEnum().notNull().default('PENDING'),
    postId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    attachedAt: timestamp({ precision: 3 }),
    lastAccessAt: timestamp({ precision: 3 }),
    tier: varchar({ length: 8 }).notNull().default('hot'),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'Media_pkey', columns: [t.id] }),
    index('Media_status_createdAt_idx').on(t.status, t.createdAt),
    index('Media_postId_idx').on(t.postId),
    index('Media_userId_idx').on(t.userId),
    foreignKey({ name: 'Media_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'Media_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const libraryDocument = pgTable(
  'library_document',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: text().notNull(),
    description: text().notNull().default(''),
    pages: integer().notNull().default(0),
    format: text().notNull().default('pdf'),
    pdfKey: text().notNull(),
    coverKey: text(),
    sizeBytes: integer().notNull().default(0),
    uploadedByUserId: text(),
    reported: boolean().notNull().default(false),
    hidden: boolean().notNull().default(false),
    official: boolean().notNull().default(false),
    position: integer().notNull().default(0),
    originFilename: text(),
    toc: jsonb().$type<JsonValue>(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'library_document_pkey', columns: [t.id] }),
    uniqueIndex('library_document_slug_key').on(t.slug),
    uniqueIndex('library_document_originFilename_key').on(t.originFilename),
    index('library_document_createdAt_idx').on(t.createdAt),
    index('library_document_uploadedByUserId_idx').on(t.uploadedByUserId),
    index('library_document_official_idx').on(t.official),
    index('library_document_title_trgm_idx').using('gin', sql`rmh_search_norm(title) gin_trgm_ops`),
    index('library_document_description_trgm_idx').using('gin', sql`rmh_search_norm(description) gin_trgm_ops`),
    foreignKey({
      name: 'library_document_uploadedByUserId_fkey',
      columns: [t.uploadedByUserId],
      foreignColumns: [user.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const libraryCollection = pgTable(
  'library_collection',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: text().notNull(),
    description: text().notNull().default(''),
    ownerUserId: text(),
    official: boolean().notNull().default(false),
    coverKey: text(),
    hidden: boolean().notNull().default(false),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'library_collection_pkey', columns: [t.id] }),
    uniqueIndex('library_collection_slug_key').on(t.slug),
    index('library_collection_ownerUserId_idx').on(t.ownerUserId),
    index('library_collection_official_idx').on(t.official),
    foreignKey({ name: 'library_collection_ownerUserId_fkey', columns: [t.ownerUserId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const libraryCollectionItem = pgTable(
  'library_collection_item',
  {
    id: text().notNull().$defaultFn(cuid),
    collectionId: text().notNull(),
    bookSlug: text().notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'library_collection_item_pkey', columns: [t.id] }),
    uniqueIndex('library_collection_item_collectionId_bookSlug_key').on(t.collectionId, t.bookSlug),
    foreignKey({
      name: 'library_collection_item_collectionId_fkey',
      columns: [t.collectionId],
      foreignColumns: [libraryCollection.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const libraryQuotaRequest = pgTable(
  'library_quota_request',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    requestedTotal: integer().notNull(),
    reason: text().notNull().default(''),
    status: text().notNull().default('pending'),
    decidedByUserId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    decidedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'library_quota_request_pkey', columns: [t.id] }),
    index('library_quota_request_status_idx').on(t.status),
    index('library_quota_request_userId_idx').on(t.userId),
    foreignKey({ name: 'library_quota_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const album = pgTable(
  'album',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: text().notNull(),
    description: text().notNull().default(''),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'album_pkey', columns: [t.id] }),
    uniqueIndex('album_slug_key').on(t.slug),
    index('album_position_idx').on(t.position),
  ],
);

export const albumSlide = pgTable(
  'album_slide',
  {
    id: text().notNull().$defaultFn(cuid),
    albumId: text().notNull(),
    type: text().notNull(),
    position: integer().notNull().default(0),
    fullKey: text(),
    srcKey: text().notNull(),
    thumbKey: text().notNull(),
    mime: text(),
    alt: text().notNull().default(''),
    download: text().notNull().default(''),
    uploadKey: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'album_slide_pkey', columns: [t.id] }),
    index('album_slide_albumId_position_idx').on(t.albumId, t.position),
    uniqueIndex('album_slide_albumId_uploadKey_key').on(t.albumId, t.uploadKey),
    foreignKey({ name: 'album_slide_albumId_fkey', columns: [t.albumId], foreignColumns: [album.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const saveFolder = pgTable(
  'save_folder',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    sortOrder: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'save_folder_pkey', columns: [t.id] }),
    index('save_folder_userId_sortOrder_idx').on(t.userId, t.sortOrder),
    foreignKey({ name: 'save_folder_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const savedItem = pgTable(
  'saved_item',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    folderId: text(),
    entityType: varchar({ length: 24 }).notNull(),
    entityId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    note: varchar({ length: 500 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'saved_item_pkey', columns: [t.id] }),
    index('saved_item_userId_folderId_createdAt_idx').on(t.userId, t.folderId, t.createdAt.desc().nullsFirst()),
    index('saved_item_entityType_entityId_idx').on(t.entityType, t.entityId),
    uniqueIndex('saved_item_userId_entityType_entityId_key').on(t.userId, t.entityType, t.entityId),
    index('saved_item_folderId_idx').on(t.folderId),
    foreignKey({ name: 'saved_item_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'saved_item_folderId_fkey', columns: [t.folderId], foreignColumns: [saveFolder.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const historyEntry = pgTable(
  'history_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    entityType: varchar({ length: 24 }).notNull(),
    entityId: text().notNull(),
    position: integer(),
    duration: integer(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'history_entry_pkey', columns: [t.id] }),
    index('history_entry_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    uniqueIndex('history_entry_userId_entityType_entityId_key').on(t.userId, t.entityType, t.entityId),
    foreignKey({ name: 'history_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingHighlight = pgTable(
  'reading_highlight',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    docKind: readingDocKindEnum().notNull(),
    docKey: varchar({ length: 200 }).notNull(),
    unit: varchar({ length: 16 }).notNull().default(''),
    exact: varchar({ length: 2000 }).notNull(),
    prefix: varchar({ length: 64 }).notNull().default(''),
    suffix: varchar({ length: 64 }).notNull().default(''),
    start: integer().notNull(),
    end: integer().notNull(),
    version: varchar({ length: 16 }).notNull().default(''),
    note: varchar({ length: 2000 }),
    isPublic: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_highlight_pkey', columns: [t.id] }),
    index('reading_highlight_userId_docKind_docKey_idx').on(t.userId, t.docKind, t.docKey),
    index('reading_highlight_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    index('reading_highlight_docKind_docKey_isPublic_idx').on(t.docKind, t.docKey, t.isPublic),
    foreignKey({ name: 'reading_highlight_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingPassageStat = pgTable(
  'reading_passage_stat',
  {
    id: text().notNull().$defaultFn(cuid),
    docKind: readingDocKindEnum().notNull(),
    docKey: varchar({ length: 200 }).notNull(),
    unit: varchar({ length: 16 }).notNull().default(''),
    passage: varchar({ length: 24 }).notNull(),
    sample: varchar({ length: 400 }).notNull(),
    start: integer().notNull().default(0),
    readers: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_passage_stat_pkey', columns: [t.id] }),
    index('reading_passage_stat_docKind_docKey_readers_idx').on(t.docKind, t.docKey, t.readers),
    uniqueIndex('reading_passage_stat_docKind_docKey_unit_passage_key').on(t.docKind, t.docKey, t.unit, t.passage),
  ],
);

export const readingHighlightPassage = pgTable(
  'reading_highlight_passage',
  {
    highlightId: text().notNull(),
    statId: text().notNull(),
    userId: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_highlight_passage_pkey', columns: [t.highlightId, t.statId] }),
    index('reading_highlight_passage_statId_userId_idx').on(t.statId, t.userId),
    foreignKey({
      name: 'reading_highlight_passage_highlightId_fkey',
      columns: [t.highlightId],
      foreignColumns: [readingHighlight.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'reading_highlight_passage_statId_fkey',
      columns: [t.statId],
      foreignColumns: [readingPassageStat.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingGoal = pgTable(
  'reading_goal',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    year: integer().notNull(),
    unit: readingGoalUnitEnum().notNull(),
    target: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_goal_pkey', columns: [t.id] }),
    uniqueIndex('reading_goal_userId_year_key').on(t.userId, t.year),
    foreignKey({ name: 'reading_goal_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingShelfEntry = pgTable(
  'reading_shelf_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    docSlug: varchar({ length: 200 }).notNull(),
    title: varchar({ length: 300 }).notNull(),
    shelf: readingShelfEnum().notNull(),
    pages: integer().notNull().default(0),
    finishedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_shelf_entry_pkey', columns: [t.id] }),
    index('reading_shelf_entry_userId_shelf_updatedAt_idx').on(t.userId, t.shelf, t.updatedAt.desc().nullsFirst()),
    index('reading_shelf_entry_userId_finishedAt_idx').on(t.userId, t.finishedAt),
    uniqueIndex('reading_shelf_entry_userId_docSlug_key').on(t.userId, t.docSlug),
    foreignKey({ name: 'reading_shelf_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingPrefs = pgTable(
  'reading_prefs',
  {
    userId: text().notNull(),
    wantPublic: boolean().notNull().default(false),
    readingPublic: boolean().notNull().default(false),
    readPublic: boolean().notNull().default(false),
    trackTime: boolean().notNull().default(false),
    weeklyMinutesTarget: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_prefs_pkey', columns: [t.userId] }),
    foreignKey({ name: 'reading_prefs_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingTimeDay = pgTable(
  'reading_time_day',
  {
    userId: text().notNull(),
    day: varchar({ length: 10 }).notNull(),
    docKind: readingDocKindEnum().notNull(),
    docKey: varchar({ length: 200 }).notNull(),
    seconds: integer().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_time_day_pkey', columns: [t.userId, t.day, t.docKind, t.docKey] }),
    foreignKey({ name: 'reading_time_day_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const newsStory = pgTable(
  'news_story',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: text().notNull(),
    title: varchar({ length: 160 }).notNull(),
    summary: varchar({ length: 600 }).notNull().default(''),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'news_story_pkey', columns: [t.id] }),
    uniqueIndex('news_story_slug_key').on(t.slug),
    foreignKey({ name: 'news_story_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const newsStoryArticle = pgTable(
  'news_story_article',
  {
    id: text().notNull().$defaultFn(cuid),
    storyId: text().notNull(),
    articleSlug: text().notNull(),
    addedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'news_story_article_pkey', columns: [t.id] }),
    uniqueIndex('news_story_article_articleSlug_key').on(t.articleSlug),
    index('news_story_article_storyId_idx').on(t.storyId),
    foreignKey({ name: 'news_story_article_storyId_fkey', columns: [t.storyId], foreignColumns: [newsStory.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const newsStoryFollow = pgTable(
  'news_story_follow',
  {
    storyId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'news_story_follow_pkey', columns: [t.storyId, t.userId] }),
    index('news_story_follow_userId_idx').on(t.userId),
    foreignKey({ name: 'news_story_follow_storyId_fkey', columns: [t.storyId], foreignColumns: [newsStory.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'news_story_follow_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const glossaryTerm = pgTable(
  'glossary_term',
  {
    id: text().notNull().$defaultFn(cuid),
    term: varchar({ length: 80 }).notNull(),
    termKey: varchar({ length: 80 }).notNull(),
    aliases: text().array(),
    definition: varchar({ length: 600 }).notNull(),
    linkUrl: varchar({ length: 300 }),
    createdById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'glossary_term_pkey', columns: [t.id] }),
    uniqueIndex('glossary_term_termKey_key').on(t.termKey),
    foreignKey({ name: 'glossary_term_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const readingSubscription = pgTable(
  'reading_subscription',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    kind: varchar({ length: 16 }).notNull(),
    target: varchar({ length: 80 }).notNull().default(''),
    inApp: boolean().notNull().default(true),
    email: boolean().notNull().default(false),
    lastEmailedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'reading_subscription_pkey', columns: [t.id] }),
    index('reading_subscription_kind_target_idx').on(t.kind, t.target),
    uniqueIndex('reading_subscription_userId_kind_target_key').on(t.userId, t.kind, t.target),
    foreignKey({ name: 'reading_subscription_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const readingFanoutCursor = pgTable(
  'reading_fanout_cursor',
  {
    name: text().notNull(),
    lastSeenAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'reading_fanout_cursor_pkey', columns: [t.name] })],
);

export const libraryReaderMark = pgTable(
  'library_reader_mark',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    docSlug: varchar({ length: 200 }).notNull(),
    clientId: varchar({ length: 40 }).notNull(),
    kind: varchar({ length: 8 }).notNull(),
    page: integer().notNull(),
    location: varchar({ length: 200 }),
    label: varchar({ length: 120 }),
    body: varchar({ length: 2000 }),
    deletedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'library_reader_mark_pkey', columns: [t.id] }),
    index('library_reader_mark_userId_kind_updatedAt_idx').on(t.userId, t.kind, t.updatedAt.desc().nullsFirst()),
    uniqueIndex('library_reader_mark_userId_docSlug_clientId_key').on(t.userId, t.docSlug, t.clientId),
    foreignKey({ name: 'library_reader_mark_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
