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
import { cuid, type JsonValue } from './columns';
import { user } from './auth';

export const rmhCharacter = pgTable(
  'rmh_character',
  {
    id: text().notNull(),
    userId: text().notNull(),
    system: text().notNull(),
    name: text().notNull().default(''),
    data: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmh_character_pkey', columns: [t.id] }),
    index('rmh_character_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'rmh_character_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhCharacterParty = pgTable(
  'rmh_character_party',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    name: varchar({ length: 60 }).notNull(),
    system: varchar({ length: 8 }).notNull(),
    inviteCode: varchar({ length: 16 }).notNull(),
    initiative: jsonb().$type<JsonValue>().notNull().default([]),
    turnIndex: integer().notNull().default(0),
    orderVersion: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmh_character_party_pkey', columns: [t.id] }),
    uniqueIndex('rmh_character_party_inviteCode_key').on(t.inviteCode),
    index('rmh_character_party_ownerId_idx').on(t.ownerId),
    foreignKey({ name: 'rmh_character_party_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhCharacterPartyMember = pgTable(
  'rmh_character_party_member',
  {
    partyId: text().notNull(),
    userId: text().notNull(),
    characterId: text().notNull(),
    sheetShared: boolean().notNull().default(false),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmh_character_party_member_pkey', columns: [t.partyId, t.userId] }),
    index('rmh_character_party_member_userId_idx').on(t.userId),
    index('rmh_character_party_member_characterId_idx').on(t.characterId),
    foreignKey({
      name: 'rmh_character_party_member_partyId_fkey',
      columns: [t.partyId],
      foreignColumns: [rmhCharacterParty.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmh_character_party_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'rmh_character_party_member_characterId_fkey',
      columns: [t.characterId],
      foreignColumns: [rmhCharacter.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhCharacterPartyRoll = pgTable(
  'rmh_character_party_roll',
  {
    id: text().notNull().$defaultFn(cuid),
    partyId: text().notNull(),
    userId: text().notNull(),
    characterId: text(),
    kind: varchar({ length: 12 }).notNull(),
    label: varchar({ length: 40 }).notNull(),
    notation: varchar({ length: 64 }).notNull(),
    dice: integer().array(),
    modifier: integer().notNull(),
    total: integer().notNull(),
    mode: varchar({ length: 12 }).notNull(),
    visibility: varchar({ length: 6 }).notNull(),
    dc: integer(),
    degree: varchar({ length: 16 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmh_character_party_roll_pkey', columns: [t.id] }),
    index('rmh_character_party_roll_partyId_createdAt_idx').on(t.partyId, t.createdAt),
    index('rmh_character_party_roll_userId_idx').on(t.userId),
    foreignKey({
      name: 'rmh_character_party_roll_partyId_fkey',
      columns: [t.partyId],
      foreignColumns: [rmhCharacterParty.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'rmh_character_party_roll_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
