/**
 * The worlds a player keeps on their account, for games that run on their own machine (docs/cloud-saves.md). A save is
 * a file only the game can read. Its bytes are in object storage, and here is which one is the newest.
 */
import { sql } from 'drizzle-orm';
import {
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

const created = () =>
  timestamp({ precision: 3 })
    .notNull()
    .default(sql`CURRENT_TIMESTAMP`);

export const cloudSave = pgTable(
  'cloud_save',
  {
    /** Chosen by the game when it first sends the save, so that sending it again never makes a second one. */
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    game: varchar({ length: 40 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    /** Number of the newest version. A new one names the one it was made from, and is refused if that is not this. */
    rev: integer().notNull().default(0),
    createdAt: created(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'cloud_save_pkey', columns: [t.id] }),
    index('cloud_save_userId_game_idx').on(t.userId, t.game),
    foreignKey({ name: 'cloud_save_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const cloudSaveVersion = pgTable(
  'cloud_save_version',
  {
    id: text().notNull().$defaultFn(cuid),
    saveId: text().notNull(),
    rev: integer().notNull(),
    storageKey: text().notNull(),
    sha256: varchar({ length: 64 }).notNull(),
    size: integer().notNull(),
    /** Of the game that wrote it, and of its save format. */
    version: varchar({ length: 32 }).notNull(),
    format: integer().notNull(),
    playedSeconds: integer().notNull(),
    /** What the player calls the computer it was written on. */
    device: varchar({ length: 40 }),
    createdAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'cloud_save_version_pkey', columns: [t.id] }),
    uniqueIndex('cloud_save_version_saveId_rev_key').on(t.saveId, t.rev),
    foreignKey({ name: 'cloud_save_version_saveId_fkey', columns: [t.saveId], foreignColumns: [cloudSave.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
