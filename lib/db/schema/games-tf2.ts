import { sql } from 'drizzle-orm';
import {
  boolean,
  bytea,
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

export const tf2HudVisibilityEnum = pgEnum('tf2_hud_visibility', ['PRIVATE', 'UNLISTED', 'PUBLIC']);

export type Tf2HudVisibility = (typeof tf2HudVisibilityEnum.enumValues)[number];

export const tf2Hud = pgTable(
  'tf2_hud',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    slug: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    description: varchar({ length: 2000 }).notNull().default(''),
    tags: text().array(),
    visibility: tf2HudVisibilityEnum().notNull().default('PRIVATE'),
    baseCommit: varchar({ length: 64 }).notNull(),
    forkOfId: text(),
    latestVersion: integer().notNull().default(0),
    fileCount: integer().notNull().default(0),
    totalBytes: integer().notNull().default(0),
    likeCount: integer().notNull().default(0),
    forkCount: integer().notNull().default(0),
    downloadCount: integer().notNull().default(0),
    moderatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_hud_pkey', columns: [t.id] }),
    uniqueIndex('tf2_hud_slug_key').on(t.slug),
    index('tf2_hud_visibility_updatedAt_idx').on(t.visibility, t.updatedAt.desc().nullsFirst()),
    index('tf2_hud_visibility_likeCount_idx').on(t.visibility, t.likeCount.desc().nullsFirst()),
    index('tf2_hud_visibility_forkCount_idx').on(t.visibility, t.forkCount.desc().nullsFirst()),
    index('tf2_hud_ownerId_updatedAt_idx').on(t.ownerId, t.updatedAt.desc().nullsFirst()),
    index('tf2_hud_forkOfId_idx').on(t.forkOfId),
    foreignKey({ name: 'tf2_hud_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tf2_hud_forkOfId_fkey', columns: [t.forkOfId], foreignColumns: [tf2Hud.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const tf2HudVersion = pgTable(
  'tf2_hud_version',
  {
    id: text().notNull().$defaultFn(cuid),
    hudId: text().notNull(),
    number: integer().notNull(),
    message: varchar({ length: 200 }).notNull().default(''),
    autosave: boolean().notNull().default(false),
    manifest: jsonb().$type<JsonValue>().notNull(),
    fileCount: integer().notNull().default(0),
    totalBytes: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_hud_version_pkey', columns: [t.id] }),
    uniqueIndex('tf2_hud_version_hudId_number_key').on(t.hudId, t.number),
    foreignKey({ name: 'tf2_hud_version_hudId_fkey', columns: [t.hudId], foreignColumns: [tf2Hud.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tf2HudLike = pgTable(
  'tf2_hud_like',
  {
    userId: text().notNull(),
    hudId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_hud_like_pkey', columns: [t.userId, t.hudId] }),
    index('tf2_hud_like_hudId_idx').on(t.hudId),
    foreignKey({ name: 'tf2_hud_like_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tf2_hud_like_hudId_fkey', columns: [t.hudId], foreignColumns: [tf2Hud.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tf2HudShare = pgTable(
  'tf2_hud_share',
  {
    id: text().notNull().$defaultFn(cuid),
    hudId: text().notNull(),
    token: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_hud_share_pkey', columns: [t.id] }),
    uniqueIndex('tf2_hud_share_token_key').on(t.token),
    index('tf2_hud_share_hudId_idx').on(t.hudId),
    foreignKey({ name: 'tf2_hud_share_hudId_fkey', columns: [t.hudId], foreignColumns: [tf2Hud.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tf2HudBlob = pgTable(
  'tf2_hud_blob',
  {
    sha1: varchar({ length: 40 }).notNull(),
    size: integer().notNull(),
    encoding: varchar({ length: 8 }).notNull().default('none'),
    storedSize: integer().notNull().default(0),
    storageKey: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'tf2_hud_blob_pkey', columns: [t.sha1] })],
);

export const tf2HudUserBlob = pgTable(
  'tf2_hud_user_blob',
  {
    userId: text().notNull(),
    sha1: varchar({ length: 40 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_hud_user_blob_pkey', columns: [t.userId, t.sha1] }),
    index('tf2_hud_user_blob_sha1_idx').on(t.sha1),
    foreignKey({ name: 'tf2_hud_user_blob_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tf2_hud_user_blob_sha1_fkey', columns: [t.sha1], foreignColumns: [tf2HudBlob.sha1] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tf2Loadout = pgTable(
  'tf2_loadout',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    slug: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    description: varchar({ length: 2000 }).notNull().default(''),
    tfClass: varchar({ length: 12 }).notNull(),
    slots: jsonb().$type<JsonValue>().notNull(),
    itemIds: integer().array(),
    visibility: tf2HudVisibilityEnum().notNull().default('PRIVATE'),
    forkOfId: text(),
    likeCount: integer().notNull().default(0),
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
    primaryKey({ name: 'tf2_loadout_pkey', columns: [t.id] }),
    uniqueIndex('tf2_loadout_slug_key').on(t.slug),
    index('tf2_loadout_visibility_updatedAt_idx').on(t.visibility, t.updatedAt.desc().nullsFirst()),
    index('tf2_loadout_visibility_likeCount_idx').on(t.visibility, t.likeCount.desc().nullsFirst()),
    index('tf2_loadout_visibility_tfClass_idx').on(t.visibility, t.tfClass),
    index('tf2_loadout_ownerId_updatedAt_idx').on(t.ownerId, t.updatedAt.desc().nullsFirst()),
    index('tf2_loadout_forkOfId_idx').on(t.forkOfId),
    index('tf2_loadout_itemIds_idx').using('gin', t.itemIds),
    foreignKey({ name: 'tf2_loadout_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tf2_loadout_forkOfId_fkey', columns: [t.forkOfId], foreignColumns: [tf2Loadout.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const tf2LoadoutLike = pgTable(
  'tf2_loadout_like',
  {
    userId: text().notNull(),
    loadoutId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tf2_loadout_like_pkey', columns: [t.userId, t.loadoutId] }),
    index('tf2_loadout_like_loadoutId_idx').on(t.loadoutId),
    foreignKey({ name: 'tf2_loadout_like_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tf2_loadout_like_loadoutId_fkey', columns: [t.loadoutId], foreignColumns: [tf2Loadout.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tf2LoadoutCatalog = pgTable(
  'tf2_loadout_catalog',
  {
    id: text().notNull(),
    hash: varchar({ length: 40 }).notNull(),
    etag: varchar({ length: 200 }),
    label: varchar({ length: 120 }).notNull(),
    itemCount: integer().notNull(),
    hasIcons: boolean().notNull().default(false),
    data: bytea().notNull(),
    builtAt: timestamp({ precision: 3 }).notNull(),
    checkedAt: timestamp({ precision: 3 }).notNull(),
  },
  (t): PgTableExtraConfigValue[] => [primaryKey({ name: 'tf2_loadout_catalog_pkey', columns: [t.id] })],
);
