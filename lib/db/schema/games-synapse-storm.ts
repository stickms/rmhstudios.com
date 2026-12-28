import { sql } from 'drizzle-orm';
import {
  boolean,
  doublePrecision,
  foreignKey,
  index,
  integer,
  pgEnum,
  pgTable,
  type PgTableExtraConfigValue,
  primaryKey,
  text,
  timestamp,
  uniqueIndex,
} from 'drizzle-orm/pg-core';
import { cuid } from './columns';
import { user } from './auth';

export const sSLobbyStatusEnum = pgEnum('SSLobbyStatus', ['WAITING', 'IN_MATCH', 'CLOSED']);

export type SSLobbyStatus = (typeof sSLobbyStatusEnum.enumValues)[number];

export const sSMatchStatusEnum = pgEnum('SSMatchStatus', ['RUNNING', 'FINISHED']);

export type SSMatchStatus = (typeof sSMatchStatusEnum.enumValues)[number];

export const synapseStormPlayer = pgTable(
  'synapse_storm_player',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    highScore: integer().notNull().default(0),
    puzzlesSolved: integer().notNull().default(0),
    maxCombo: integer().notNull().default(0),
    peakDifficulty: doublePrecision().notNull().default(1),
    totalTime: doublePrecision().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`)
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'synapse_storm_player_pkey', columns: [t.id] }),
    uniqueIndex('synapse_storm_player_userId_key').on(t.userId),
    index('synapse_storm_player_highScore_idx').on(t.highScore.desc().nullsFirst()),
    foreignKey({ name: 'synapse_storm_player_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sSLobby = pgTable(
  'ss_lobby',
  {
    id: text().notNull().$defaultFn(cuid),
    code: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    status: sSLobbyStatusEnum().notNull().default('WAITING'),
    hostUserId: text().notNull(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ss_lobby_pkey', columns: [t.id] }),
    uniqueIndex('ss_lobby_code_key').on(t.code),
  ],
);

export const sSLobbyMember = pgTable(
  'ss_lobby_member',
  {
    id: text().notNull().$defaultFn(cuid),
    lobbyId: text().notNull(),
    userId: text().notNull(),
    displayName: text().notNull(),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    lastSeenAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    isReady: boolean().notNull().default(false),
    isHost: boolean().notNull().default(false),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ss_lobby_member_pkey', columns: [t.id] }),
    uniqueIndex('ss_lobby_member_lobbyId_userId_key').on(t.lobbyId, t.userId),
    foreignKey({ name: 'ss_lobby_member_lobbyId_fkey', columns: [t.lobbyId], foreignColumns: [sSLobby.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sSMatch = pgTable(
  'ss_match',
  {
    id: text().notNull().$defaultFn(cuid),
    lobbyId: text().notNull(),
    seed: integer().notNull(),
    startAt: timestamp({ precision: 3 }).notNull(),
    endAt: timestamp({ precision: 3 }),
    status: sSMatchStatusEnum().notNull().default('RUNNING'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ss_match_pkey', columns: [t.id] }),
    index('ss_match_lobbyId_idx').on(t.lobbyId),
    foreignKey({ name: 'ss_match_lobbyId_fkey', columns: [t.lobbyId], foreignColumns: [sSLobby.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const sSPlayerMatch = pgTable(
  'ss_player_match',
  {
    id: text().notNull().$defaultFn(cuid),
    matchId: text().notNull(),
    lobbyId: text().notNull(),
    userId: text().notNull(),
    displayName: text().notNull(),
    score: integer().notNull().default(0),
    maxCombo: integer().notNull().default(0),
    puzzlesSolved: integer().notNull().default(0),
    puzzlesMissed: integer().notNull().default(0),
    finishedAt: timestamp({ precision: 3 }),
    lastUpdateAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ss_player_match_pkey', columns: [t.id] }),
    index('ss_player_match_lobbyId_idx').on(t.lobbyId),
    index('ss_player_match_userId_lastUpdateAt_idx').on(t.userId, t.lastUpdateAt.desc().nullsFirst()),
    uniqueIndex('ss_player_match_matchId_userId_key').on(t.matchId, t.userId),
    foreignKey({ name: 'ss_player_match_matchId_fkey', columns: [t.matchId], foreignColumns: [sSMatch.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
