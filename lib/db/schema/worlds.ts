/**
 * Worlds that players host in turn (docs/hosted-worlds.md). The site keeps who may enter, who hosts now and the last
 * saves. The bytes of a save are in object storage.
 */
import { sql } from 'drizzle-orm';
import {
  boolean,
  foreignKey,
  index,
  integer,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
  varchar,
} from 'drizzle-orm/pg-core';
import { user } from './auth';
import { cuid } from './columns';

const at = () => timestamp({ precision: 3 });
const created = () =>
  at()
    .notNull()
    .default(sql`CURRENT_TIMESTAMP`);

export const hostedWorld = pgTable(
  'hosted_world',
  {
    id: text().notNull().$defaultFn(cuid),
    game: varchar({ length: 40 }).notNull(),
    ownerId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    /** Anybody may find and enter it. Else only who has the code. */
    listed: boolean().notNull().default(false),
    /** What friends type, without the dash. */
    code: varchar({ length: 8 }).notNull(),
    passwordHash: text(),
    /** Goes up with every new password: who got in under an older one has to give the new one. */
    passwordVersion: integer().notNull().default(0),
    maxPlayers: integer().notNull(),
    /** Number of the last host. Whatever a host writes names it, so one that was replaced can write no more. */
    epoch: integer().notNull().default(0),
    hostId: text(),
    /** Signs the tickets of this epoch's guests. Only its host gets it. */
    hostKey: text(),
    beatAt: at(),
    leaseUntil: at(),
    /** The one player who may take over until then. */
    passTo: text(),
    passUntil: at(),
    playerIds: text().array().notNull().default([]),
    /** Addresses the host can be reached at. Never in a list, only in the answer to who may enter. */
    direct: text().array().notNull().default([]),
    version: varchar({ length: 32 }),
    build: varchar({ length: 64 }),
    /** The save format the host's game writes. What the last save is in stands with that save. */
    format: integer(),
    playedSeconds: integer().notNull().default(0),
    lastPlayedAt: at(),
    createdAt: created(),
    updatedAt: at()
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hosted_world_pkey', columns: [t.id] }),
    uniqueIndex('hosted_world_code_key').on(t.code),
    index('hosted_world_ownerId_idx').on(t.ownerId),
    index('hosted_world_game_listed_lastPlayedAt_idx').on(t.game, t.listed, t.lastPlayedAt),
    foreignKey({ name: 'hosted_world_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const hostedWorldMember = pgTable(
  'hosted_world_member',
  {
    worldId: text().notNull(),
    userId: text().notNull(),
    passwordVersion: integer().notNull().default(0),
    banned: boolean().notNull().default(false),
    joinedAt: created(),
    lastSeenAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hosted_world_member_pkey', columns: [t.worldId, t.userId] }),
    index('hosted_world_member_userId_lastSeenAt_idx').on(t.userId, t.lastSeenAt),
    foreignKey({ name: 'hosted_world_member_worldId_fkey', columns: [t.worldId], foreignColumns: [hostedWorld.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'hosted_world_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const hostedWorldSave = pgTable(
  'hosted_world_save',
  {
    id: text().notNull().$defaultFn(cuid),
    worldId: text().notNull(),
    epoch: integer().notNull(),
    /** Who hosted when it was written. */
    byId: text(),
    storageKey: text().notNull(),
    size: integer().notNull(),
    version: varchar({ length: 32 }),
    format: integer(),
    playedSeconds: integer().notNull().default(0),
    createdAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'hosted_world_save_pkey', columns: [t.id] }),
    index('hosted_world_save_worldId_createdAt_idx').on(t.worldId, t.createdAt),
    index('hosted_world_save_byId_idx').on(t.byId),
    foreignKey({ name: 'hosted_world_save_worldId_fkey', columns: [t.worldId], foreignColumns: [hostedWorld.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'hosted_world_save_byId_fkey', columns: [t.byId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);
