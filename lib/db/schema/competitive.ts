import { sql } from 'drizzle-orm';
import {
  boolean,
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
  varchar,
} from 'drizzle-orm/pg-core';
import { cuid } from './columns';
import { user } from './auth';
import { userBuild } from './builds';

export const wagerMatchStatusEnum = pgEnum('WagerMatchStatus', [
  'OPEN',
  'ACCEPTED',
  'LIVE',
  'SETTLED',
  'DISPUTED',
  'CANCELLED',
  'EXPIRED',
]);

export type WagerMatchStatus = (typeof wagerMatchStatusEnum.enumValues)[number];

export const tournamentFormatEnum = pgEnum('TournamentFormat', ['SINGLE_ELIM', 'ROUND_ROBIN', 'DOUBLE_ELIM', 'SWISS']);

export type TournamentFormat = (typeof tournamentFormatEnum.enumValues)[number];

export const tournamentStatusEnum = pgEnum('TournamentStatus', ['REGISTRATION', 'LIVE', 'COMPLETE', 'CANCELLED']);

export type TournamentStatus = (typeof tournamentStatusEnum.enumValues)[number];

export const tournamentMatchStateEnum = pgEnum('TournamentMatchState', [
  'PENDING',
  'READY',
  'LIVE',
  'COMPLETE',
  'BYE',
  'CANCELLED',
]);

export type TournamentMatchState = (typeof tournamentMatchStateEnum.enumValues)[number];

export const eloRating = pgTable(
  'elo_rating',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    game: varchar({ length: 40 }).notNull(),
    rating: integer().notNull().default(1000),
    wins: integer().notNull().default(0),
    losses: integer().notNull().default(0),
    draws: integer().notNull().default(0),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'elo_rating_pkey', columns: [t.id] }),
    index('elo_rating_game_rating_idx').on(t.game, t.rating.desc().nullsFirst()),
    uniqueIndex('elo_rating_userId_game_key').on(t.userId, t.game),
    foreignKey({ name: 'elo_rating_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rankedChallenge = pgTable(
  'ranked_challenge',
  {
    id: text().notNull().$defaultFn(cuid),
    game: varchar({ length: 40 }).notNull(),
    challengerId: text().notNull(),
    opponentId: text().notNull(),
    status: varchar({ length: 12 }).notNull().default('pending'),
    winnerId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    resolvedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ranked_challenge_pkey', columns: [t.id] }),
    index('ranked_challenge_opponentId_status_idx').on(t.opponentId, t.status),
    index('ranked_challenge_challengerId_status_idx').on(t.challengerId, t.status),
    foreignKey({ name: 'ranked_challenge_challengerId_fkey', columns: [t.challengerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ranked_challenge_opponentId_fkey', columns: [t.opponentId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const wagerMatch = pgTable(
  'wager_match',
  {
    id: text().notNull().$defaultFn(cuid),
    gameId: varchar({ length: 64 }).notNull(),
    challengerId: text().notNull(),
    opponentId: text(),
    stakeCoins: integer().notNull(),
    potCoins: integer().notNull().default(0),
    rakeBps: integer().notNull().default(0),
    status: wagerMatchStatusEnum().notNull().default('OPEN'),
    winnerId: text(),
    challengerReportedWinnerId: text(),
    opponentReportedWinnerId: text(),
    resultSource: varchar({ length: 24 }),
    gameSessionRef: varchar({ length: 96 }),
    adminNote: varchar({ length: 500 }),
    acceptedAt: timestamp({ precision: 3 }),
    settledAt: timestamp({ precision: 3 }),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'wager_match_pkey', columns: [t.id] }),
    index('wager_match_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('wager_match_challengerId_status_idx').on(t.challengerId, t.status),
    index('wager_match_opponentId_status_idx').on(t.opponentId, t.status),
    index('wager_match_gameId_status_idx').on(t.gameId, t.status),
    index('wager_match_gameSessionRef_idx').on(t.gameSessionRef),
    foreignKey({ name: 'wager_match_challengerId_fkey', columns: [t.challengerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'wager_match_opponentId_fkey', columns: [t.opponentId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({ name: 'wager_match_winnerId_fkey', columns: [t.winnerId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const tournament = pgTable(
  'tournament',
  {
    id: text().notNull().$defaultFn(cuid),
    name: varchar({ length: 120 }).notNull(),
    gameId: varchar({ length: 64 }).notNull(),
    format: tournamentFormatEnum().notNull().default('SINGLE_ELIM'),
    status: tournamentStatusEnum().notNull().default('REGISTRATION'),
    entryFeeCoins: integer().notNull().default(0),
    prizePoolCoins: integer().notNull().default(0),
    seedPoolCoins: integer().notNull().default(0),
    rakeBps: integer().notNull().default(0),
    maxPlayers: integer().notNull().default(8),
    minPlayers: integer().notNull().default(2),
    visibility: varchar({ length: 16 }).notNull().default('public'),
    createdById: text().notNull(),
    seasonId: varchar({ length: 64 }),
    swissRounds: integer(),
    startsAt: timestamp({ precision: 3 }),
    checkInMinutes: integer(),
    checkInNoticeAt: timestamp({ precision: 3 }),
    seeding: varchar({ length: 8 }).notNull().default('join'),
    matchDeadlineHours: integer(),
    startedAt: timestamp({ precision: 3 }),
    completedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tournament_pkey', columns: [t.id] }),
    index('tournament_status_startsAt_idx').on(t.status, t.startsAt),
    index('tournament_status_checkInNoticeAt_startsAt_idx').on(t.status, t.checkInNoticeAt, t.startsAt),
    index('tournament_gameId_status_idx').on(t.gameId, t.status),
    index('tournament_createdById_createdAt_idx').on(t.createdById, t.createdAt),
    foreignKey({ name: 'tournament_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tournamentEntrant = pgTable(
  'tournament_entrant',
  {
    id: text().notNull().$defaultFn(cuid),
    tournamentId: text().notNull(),
    userId: text().notNull(),
    seed: integer(),
    placement: integer(),
    wins: integer().notNull().default(0),
    losses: integer().notNull().default(0),
    eliminatedAt: timestamp({ precision: 3 }),
    joinedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    checkedInAt: timestamp({ precision: 3 }),
    manualSeed: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tournament_entrant_pkey', columns: [t.id] }),
    index('tournament_entrant_tournamentId_seed_idx').on(t.tournamentId, t.seed),
    index('tournament_entrant_userId_idx').on(t.userId),
    uniqueIndex('tournament_entrant_tournamentId_userId_key').on(t.tournamentId, t.userId),
    foreignKey({
      name: 'tournament_entrant_tournamentId_fkey',
      columns: [t.tournamentId],
      foreignColumns: [tournament.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'tournament_entrant_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const tournamentMatch = pgTable(
  'tournament_match',
  {
    id: text().notNull().$defaultFn(cuid),
    tournamentId: text().notNull(),
    round: integer().notNull(),
    slot: integer().notNull(),
    entrantAId: text(),
    entrantBId: text(),
    winnerEntrantId: text(),
    state: tournamentMatchStateEnum().notNull().default('PENDING'),
    nextMatchId: text(),
    nextSlot: integer(),
    bracket: varchar({ length: 2 }).notNull().default('W'),
    loserNextMatchId: text(),
    loserNextSlot: integer(),
    gameSessionRef: varchar({ length: 96 }),
    resultSource: varchar({ length: 24 }),
    scheduledAt: timestamp({ precision: 3 }),
    completedAt: timestamp({ precision: 3 }),
    deadlineAt: timestamp({ precision: 3 }),
    proposedAt: timestamp({ precision: 3 }),
    proposedById: text(),
    remindedAt: timestamp({ precision: 3 }),
    deadlineNoticeAt: timestamp({ precision: 3 }),
    agreedNoticeAt: timestamp({ precision: 3 }),
    claimedWinnerId: text(),
    claimedById: text(),
    claimedAt: timestamp({ precision: 3 }),
    disputedAt: timestamp({ precision: 3 }),
    disputedById: text(),
    disputeNote: varchar({ length: 300 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tournament_match_pkey', columns: [t.id] }),
    index('tournament_match_tournamentId_state_idx').on(t.tournamentId, t.state),
    index('tournament_match_gameSessionRef_idx').on(t.gameSessionRef),
    index('tournament_match_claimedAt_idx').on(t.claimedAt),
    index('tournament_match_deadlineAt_idx').on(t.deadlineAt),
    index('tournament_match_scheduledAt_idx').on(t.scheduledAt),
    uniqueIndex('tournament_match_tournamentId_round_slot_key').on(t.tournamentId, t.round, t.slot),
    foreignKey({
      name: 'tournament_match_tournamentId_fkey',
      columns: [t.tournamentId],
      foreignColumns: [tournament.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'tournament_match_entrantAId_fkey',
      columns: [t.entrantAId],
      foreignColumns: [tournamentEntrant.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({
      name: 'tournament_match_entrantBId_fkey',
      columns: [t.entrantBId],
      foreignColumns: [tournamentEntrant.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
    foreignKey({
      name: 'tournament_match_winnerEntrantId_fkey',
      columns: [t.winnerEntrantId],
      foreignColumns: [tournamentEntrant.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const tournamentPayout = pgTable(
  'tournament_payout',
  {
    id: text().notNull().$defaultFn(cuid),
    tournamentId: text().notNull(),
    userId: text().notNull(),
    placement: integer().notNull(),
    amountCoins: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'tournament_payout_pkey', columns: [t.id] }),
    index('tournament_payout_userId_idx').on(t.userId),
    uniqueIndex('tournament_payout_tournamentId_userId_key').on(t.tournamentId, t.userId),
    foreignKey({
      name: 'tournament_payout_tournamentId_fkey',
      columns: [t.tournamentId],
      foreignColumns: [tournament.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const speedrunCategory = pgTable(
  'speedrun_category',
  {
    id: text().notNull().$defaultFn(cuid),
    game: varchar({ length: 32 }).notNull(),
    slug: varchar({ length: 32 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    rules: varchar({ length: 2000 }).notNull(),
    metric: varchar({ length: 12 }).notNull().default('time'),
    version: varchar({ length: 16 }).notNull(),
    active: boolean().notNull().default(true),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'speedrun_category_pkey', columns: [t.id] }),
    index('speedrun_category_game_active_idx').on(t.game, t.active),
    uniqueIndex('speedrun_category_game_slug_version_key').on(t.game, t.slug, t.version),
  ],
);

export const speedrunEntry = pgTable(
  'speedrun_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    categoryId: text().notNull(),
    userId: text().notNull(),
    replayId: text().notNull(),
    timeMs: integer().notNull(),
    score: integer(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    rejectReason: varchar({ length: 200 }),
    verifiedAt: timestamp({ precision: 3 }),
    reviewedById: text(),
    reviewedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'speedrun_entry_pkey', columns: [t.id] }),
    uniqueIndex('speedrun_entry_replayId_key').on(t.replayId),
    index('speedrun_entry_categoryId_status_timeMs_idx').on(t.categoryId, t.status, t.timeMs),
    index('speedrun_entry_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({
      name: 'speedrun_entry_categoryId_fkey',
      columns: [t.categoryId],
      foreignColumns: [speedrunCategory.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'speedrun_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rankedSeasonRating = pgTable(
  'ranked_season_rating',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    game: varchar({ length: 40 }).notNull(),
    season: integer().notNull(),
    rating: integer().notNull().default(1000),
    wins: integer().notNull().default(0),
    losses: integer().notNull().default(0),
    draws: integer().notNull().default(0),
    placementsLeft: integer().notNull().default(5),
    lastPlayedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ranked_season_rating_pkey', columns: [t.id] }),
    index('ranked_season_rating_game_season_rating_idx').on(t.game, t.season, t.rating.desc().nullsFirst()),
    uniqueIndex('ranked_season_rating_userId_game_season_key').on(t.userId, t.game, t.season),
    foreignKey({ name: 'ranked_season_rating_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const bracketPick = pgTable(
  'bracket_pick',
  {
    id: text().notNull().$defaultFn(cuid),
    tournamentId: text().notNull(),
    userId: text().notNull(),
    entrantId: text().notNull(),
    role: varchar({ length: 10 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'bracket_pick_pkey', columns: [t.id] }),
    uniqueIndex('bracket_pick_tournamentId_userId_entrantId_key').on(t.tournamentId, t.userId, t.entrantId),
    foreignKey({ name: 'bracket_pick_tournamentId_fkey', columns: [t.tournamentId], foreignColumns: [tournament.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'bracket_pick_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'bracket_pick_entrantId_fkey', columns: [t.entrantId], foreignColumns: [tournamentEntrant.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJam = pgTable(
  'game_jam',
  {
    id: text().notNull().$defaultFn(cuid),
    slug: varchar({ length: 60 }).notNull(),
    title: varchar({ length: 100 }).notNull(),
    description: varchar({ length: 1000 }).notNull(),
    theme: varchar({ length: 120 }).notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    submitEndsAt: timestamp({ precision: 3 }).notNull(),
    ratingEndsAt: timestamp({ precision: 3 }).notNull(),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    themeVoting: boolean().notNull().default(false),
    themeVoteOpensAt: timestamp({ precision: 3 }),
    themeResolvedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_pkey', columns: [t.id] }),
    uniqueIndex('game_jam_slug_key').on(t.slug),
    index('game_jam_startsAt_idx').on(t.startsAt),
    foreignKey({ name: 'game_jam_createdById_fkey', columns: [t.createdById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamThemeCandidate = pgTable(
  'game_jam_theme_candidate',
  {
    id: text().notNull().$defaultFn(cuid),
    jamId: text().notNull(),
    text: varchar({ length: 120 }).notNull(),
    position: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_theme_candidate_pkey', columns: [t.id] }),
    uniqueIndex('game_jam_theme_candidate_jamId_position_key').on(t.jamId, t.position),
    foreignKey({ name: 'game_jam_theme_candidate_jamId_fkey', columns: [t.jamId], foreignColumns: [gameJam.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamThemeVote = pgTable(
  'game_jam_theme_vote',
  {
    jamId: text().notNull(),
    candidateId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_theme_vote_pkey', columns: [t.candidateId, t.userId] }),
    index('game_jam_theme_vote_jamId_userId_idx').on(t.jamId, t.userId),
    index('game_jam_theme_vote_jamId_candidateId_idx').on(t.jamId, t.candidateId),
    foreignKey({ name: 'game_jam_theme_vote_jamId_fkey', columns: [t.jamId], foreignColumns: [gameJam.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'game_jam_theme_vote_candidateId_fkey',
      columns: [t.candidateId],
      foreignColumns: [gameJamThemeCandidate.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_theme_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamThemeSuggestion = pgTable(
  'game_jam_theme_suggestion',
  {
    id: text().notNull().$defaultFn(cuid),
    jamId: text().notNull(),
    userId: text().notNull(),
    text: varchar({ length: 120 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_theme_suggestion_pkey', columns: [t.id] }),
    index('game_jam_theme_suggestion_jamId_createdAt_idx').on(t.jamId, t.createdAt),
    uniqueIndex('game_jam_theme_suggestion_jamId_userId_text_key').on(t.jamId, t.userId, t.text),
    foreignKey({ name: 'game_jam_theme_suggestion_jamId_fkey', columns: [t.jamId], foreignColumns: [gameJam.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_theme_suggestion_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamEntry = pgTable(
  'game_jam_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    jamId: text().notNull(),
    userId: text().notNull(),
    buildId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    feedbackNotifiedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_entry_pkey', columns: [t.id] }),
    index('game_jam_entry_userId_idx').on(t.userId),
    uniqueIndex('game_jam_entry_jamId_userId_key').on(t.jamId, t.userId),
    uniqueIndex('game_jam_entry_jamId_buildId_key').on(t.jamId, t.buildId),
    foreignKey({ name: 'game_jam_entry_jamId_fkey', columns: [t.jamId], foreignColumns: [gameJam.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_entry_buildId_fkey', columns: [t.buildId], foreignColumns: [userBuild.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamTeamMember = pgTable(
  'game_jam_team_member',
  {
    entryId: text().notNull(),
    userId: text().notNull(),
    jamId: text().notNull(),
    status: varchar({ length: 9 }).notNull().default('invited'),
    invitedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    respondedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_team_member_pkey', columns: [t.entryId, t.userId] }),
    index('game_jam_team_member_jamId_userId_idx').on(t.jamId, t.userId),
    foreignKey({ name: 'game_jam_team_member_entryId_fkey', columns: [t.entryId], foreignColumns: [gameJamEntry.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_team_member_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamRating = pgTable(
  'game_jam_rating',
  {
    id: text().notNull().$defaultFn(cuid),
    entryId: text().notNull(),
    raterId: text().notNull(),
    fun: integer().notNull(),
    creativity: integer().notNull(),
    theme: integer().notNull(),
    polish: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_rating_pkey', columns: [t.id] }),
    index('game_jam_rating_raterId_idx').on(t.raterId),
    uniqueIndex('game_jam_rating_entryId_raterId_key').on(t.entryId, t.raterId),
    foreignKey({ name: 'game_jam_rating_entryId_fkey', columns: [t.entryId], foreignColumns: [gameJamEntry.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_rating_raterId_fkey', columns: [t.raterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const gameJamFeedback = pgTable(
  'game_jam_feedback',
  {
    id: text().notNull().$defaultFn(cuid),
    ratingId: text().notNull(),
    entryId: text().notNull(),
    authorId: text().notNull(),
    body: varchar({ length: 1000 }).notNull(),
    anonymous: boolean().notNull().default(false),
    helpfulAt: timestamp({ precision: 3 }),
    removedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'game_jam_feedback_pkey', columns: [t.id] }),
    uniqueIndex('game_jam_feedback_ratingId_key').on(t.ratingId),
    index('game_jam_feedback_entryId_createdAt_idx').on(t.entryId, t.createdAt),
    index('game_jam_feedback_authorId_idx').on(t.authorId),
    foreignKey({ name: 'game_jam_feedback_ratingId_fkey', columns: [t.ratingId], foreignColumns: [gameJamRating.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_feedback_entryId_fkey', columns: [t.entryId], foreignColumns: [gameJamEntry.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'game_jam_feedback_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const friendlyChallenge = pgTable(
  'friendly_challenge',
  {
    id: text().notNull().$defaultFn(cuid),
    game: varchar({ length: 40 }).notNull(),
    challengerId: text().notNull(),
    opponentId: text().notNull(),
    status: varchar({ length: 12 }).notNull().default('pending'),
    handicapKind: varchar({ length: 16 }),
    handicapAmount: integer().notNull().default(0),
    handicapUserId: text(),
    ratingGap: integer().notNull().default(0),
    winnerId: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    resolvedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'friendly_challenge_pkey', columns: [t.id] }),
    index('friendly_challenge_opponentId_status_idx').on(t.opponentId, t.status),
    index('friendly_challenge_challengerId_status_idx').on(t.challengerId, t.status),
    foreignKey({ name: 'friendly_challenge_challengerId_fkey', columns: [t.challengerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'friendly_challenge_opponentId_fkey', columns: [t.opponentId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const arcadeRival = pgTable(
  'arcade_rival',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    gameId: varchar({ length: 48 }).notNull(),
    rivalUserId: text().notNull(),
    state: varchar({ length: 8 }).notNull().default('ahead'),
    lastNotifiedAt: timestamp({ precision: 3 }),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'arcade_rival_pkey', columns: [t.id] }),
    index('arcade_rival_rivalUserId_idx').on(t.rivalUserId),
    index('arcade_rival_updatedAt_idx').on(t.updatedAt),
    uniqueIndex('arcade_rival_userId_gameId_key').on(t.userId, t.gameId),
    foreignKey({ name: 'arcade_rival_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'arcade_rival_rivalUserId_fkey', columns: [t.rivalUserId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
