import {
  boolean,
  foreignKey,
  index,
  jsonb,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  varchar,
} from 'drizzle-orm/pg-core';
import { type JsonValue } from './columns';
import { user } from './auth';

export const bingoVisibilityEnum = pgEnum('BingoVisibility', ['PRIVATE', 'INVITED', 'UNLISTED', 'PUBLIC']);

export type BingoVisibility = (typeof bingoVisibilityEnum.enumValues)[number];

export const bingoSet = pgTable(
  'bingo_set',
  {
    id: varchar({ length: 10 }).notNull(),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull().default(''),
    visibility: bingoVisibilityEnum().notNull().default('PRIVATE'),
    hidden: boolean().notNull().default(false),
    setup: jsonb().$type<JsonValue>().notNull(),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    public: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bingo_set_pkey', columns: [t.id] }),
    index('bingo_set_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    index('bingo_set_visibility_updatedAt_idx').on(t.visibility, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'bingo_set_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const bingoSetMember = pgTable(
  'bingo_set_member',
  {
    setId: varchar({ length: 10 }).notNull(),
    userId: text().notNull(),
    editor: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bingo_set_member_pkey', columns: [t.setId, t.userId] }),
    index('bingo_set_member_userId_idx').on(t.userId),
    foreignKey({ name: 'bingo_set_member_setId_fkey', columns: [t.setId], foreignColumns: [bingoSet.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'bingo_set_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
