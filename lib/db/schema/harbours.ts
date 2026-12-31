/**
 * Harbours of gardens, and the ships between them (docs/harbours.md). A game sends goods from one world to another whose
 * players are away. The site keeps what was offered, whose answer is awaited and who has unloaded. It never holds goods
 * twice: each side takes what is its own once, and says so.
 */
import { sql } from 'drizzle-orm';
import {
  boolean,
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
import type { Goods } from '@/lib/harbours/harbours.contract';
import { user } from './auth';
import { cuid, type JsonValue } from './columns';
import { hostedWorld } from './worlds';

const at = () => timestamp({ precision: 3 });
const created = () =>
  at()
    .notNull()
    .default(sql`CURRENT_TIMESTAMP`);

export const harbour = pgTable(
  'harbour',
  {
    /** Drawn by the game and kept in the save of the world. */
    id: text().notNull().$defaultFn(cuid),
    game: varchar({ length: 40 }).notNull(),
    ownerId: text().notNull(),
    /** The hosted world it lies in, whose host speaks for it. Null: a world of the owner's own computer. */
    worldId: text(),
    name: varchar({ length: 60 }).notNull(),
    /** What friends type, without the dash. */
    code: varchar({ length: 8 }).notNull(),
    /** What the game wants the harbours of friends to know, such as which goods are of use here. The site does not read it. */
    about: jsonb().$type<JsonValue>().notNull().default({}),
    seenAt: created(),
    createdAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'harbour_pkey', columns: [t.id] }),
    uniqueIndex('harbour_code_key').on(t.code),
    index('harbour_ownerId_game_idx').on(t.ownerId, t.game),
    index('harbour_worldId_idx').on(t.worldId),
    foreignKey({
      name: 'harbour_ownerId_fkey',
      columns: [t.ownerId],
      foreignColumns: [user.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'harbour_worldId_fkey',
      columns: [t.worldId],
      foreignColumns: [hostedWorld.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

/** Two harbours whose ships go to each other. One row for both, the smaller id first. */
export const harbourRoute = pgTable(
  'harbour_route',
  {
    aId: text().notNull(),
    bId: text().notNull(),
    createdAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'harbour_route_pkey', columns: [t.aId, t.bId] }),
    index('harbour_route_bId_idx').on(t.bId),
    foreignKey({
      name: 'harbour_route_aId_fkey',
      columns: [t.aId],
      foreignColumns: [harbour.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'harbour_route_bId_fkey',
      columns: [t.bId],
      foreignColumns: [harbour.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const harbourVoyage = pgTable(
  'harbour_voyage',
  {
    /** Drawn by the game, so that sending a ship again never makes a second one. */
    id: text().notNull().$defaultFn(cuid),
    /** Null once that harbour is gone. The other side still gets what is its own. */
    fromId: text(),
    toId: text(),
    /** What the ship carries. It never changes. */
    cargo: jsonb().$type<Goods>().notNull(),
    /** The terms as they stand: what of the cargo stays there, and what is given for it. */
    take: jsonb().$type<Goods>().notNull(),
    pay: jsonb().$type<Goods>().notNull(),
    /** open: somebody has to answer. agreed: the terms count. home: nothing changed hands. */
    state: varchar({ length: 8 }).notNull().default('open'),
    /** Whose answer is awaited while it is open: from or to. */
    turn: varchar({ length: 8 }).notNull().default('to'),
    /** Goes up with every word. An answer names the one it answers, so nobody agrees to terms they have not seen. */
    rev: integer().notNull().default(1),
    saidAt: created(),
    /** While it is open: when the ship is there. Afterwards: when it is home again. */
    dueAt: at().notNull(),
    fromLanded: boolean().notNull().default(false),
    toLanded: boolean().notNull().default(false),
    createdAt: created(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'harbour_voyage_pkey', columns: [t.id] }),
    index('harbour_voyage_fromId_fromLanded_idx').on(t.fromId, t.fromLanded),
    index('harbour_voyage_toId_toLanded_idx').on(t.toId, t.toLanded),
    foreignKey({
      name: 'harbour_voyage_fromId_fkey',
      columns: [t.fromId],
      foreignColumns: [harbour.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({
      name: 'harbour_voyage_toId_fkey',
      columns: [t.toId],
      foreignColumns: [harbour.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);
