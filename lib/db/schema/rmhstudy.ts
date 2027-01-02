import { sql } from 'drizzle-orm';
import {
  bigint,
  bigserial,
  boolean,
  doublePrecision,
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
import { readingHighlight } from './library';

export const rmhStudyProfile = pgTable(
  'rmhstudy_profile',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    totalFocusTimeMs: bigint({ mode: 'bigint' }).notNull().default(0n),
    sessionsCompleted: integer().notNull().default(0),
    currentStreak: integer().notNull().default(0),
    longestStreak: integer().notNull().default(0),
    lastStudyDate: timestamp({ precision: 3 }),
    weeklyGoalMinutes: integer(),
    timeZone: varchar({ length: 40 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhstudy_profile_pkey', columns: [t.id] }),
    uniqueIndex('rmhstudy_profile_userId_key').on(t.userId),
    index('rmhstudy_profile_totalFocusTimeMs_idx').on(t.totalFocusTimeMs.desc().nullsFirst()),
    index('rmhstudy_profile_sessionsCompleted_idx').on(t.sessionsCompleted.desc().nullsFirst()),
    index('rmhstudy_profile_currentStreak_idx').on(t.currentStreak.desc().nullsFirst()),
    foreignKey({ name: 'rmhstudy_profile_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const rmhStudySession = pgTable(
  'rmhstudy_session',
  {
    id: text().notNull().$defaultFn(cuid),
    profileId: text().notNull(),
    userId: text().notNull(),
    roomId: text(),
    focusTimeMs: integer().notNull(),
    breakTimeMs: integer().notNull(),
    sessionsInRun: integer().notNull(),
    startedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    endedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'rmhstudy_session_pkey', columns: [t.id] }),
    index('rmhstudy_session_profileId_idx').on(t.profileId),
    index('rmhstudy_session_startedAt_idx').on(t.startedAt.desc().nullsFirst()),
    index('rmhstudy_session_userId_startedAt_idx').on(t.userId, t.startedAt.desc().nullsFirst()),
    foreignKey({
      name: 'rmhstudy_session_profileId_fkey',
      columns: [t.profileId],
      foreignColumns: [rmhStudyProfile.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcardDeck = pgTable(
  'flashcard_deck',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 100 }).notNull(),
    description: varchar({ length: 500 }),
    isPublic: boolean().notNull().default(false),
    cardCount: integer().notNull().default(0),
    clonedFromId: text(),
    sourceSyncedAt: timestamp({ precision: 3 }),
    cardsChangedAt: timestamp({ precision: 3 }),
    notifyUpdates: boolean().notNull().default(true),
    folderId: text(),
    newPerDay: integer(),
    testDate: varchar({ length: 10 }),
    extraNewDay: varchar({ length: 10 }),
    extraNew: integer().notNull().default(0),
    acceptsSuggestions: boolean().notNull().default(false),
    frontLang: varchar({ length: 16 }),
    backLang: varchar({ length: 16 }),
    moderatedAt: timestamp({ precision: 3 }),
    ratingSum: integer().notNull().default(0),
    ratingCount: integer().notNull().default(0),
    copyCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_deck_pkey', columns: [t.id] }),
    index('flashcard_deck_isPublic_updatedAt_idx').on(t.isPublic, t.updatedAt.desc().nullsFirst()),
    index('flashcard_deck_userId_clonedFromId_idx').on(t.userId, t.clonedFromId),
    index('flashcard_deck_userId_folderId_idx').on(t.userId, t.folderId),
    index('flashcard_deck_folderId_idx').on(t.folderId),
    foreignKey({ name: 'flashcard_deck_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'flashcard_deck_folderId_fkey', columns: [t.folderId], foreignColumns: [deckFolder.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const deckRating = pgTable(
  'deck_rating',
  {
    deckId: text().notNull(),
    userId: text().notNull(),
    stars: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deck_rating_pkey', columns: [t.deckId, t.userId] }),
    index('deck_rating_userId_idx').on(t.userId),
    foreignKey({ name: 'deck_rating_deckId_fkey', columns: [t.deckId], foreignColumns: [flashcardDeck.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deck_rating_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const deckFolder = pgTable(
  'deck_folder',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    position: integer().notNull(),
    collapsed: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deck_folder_pkey', columns: [t.id] }),
    index('deck_folder_userId_position_idx').on(t.userId, t.position),
    foreignKey({ name: 'deck_folder_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcard = pgTable(
  'flashcard',
  {
    id: text().notNull().$defaultFn(cuid),
    deckId: text().notNull(),
    front: text().notNull(),
    back: text().notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    kind: varchar({ length: 10 }).notNull().default('basic'),
    sourceId: text(),
    clozeIndex: integer(),
    occlusion: jsonb().$type<JsonValue>(),
    originCardId: varchar({ length: 30 }),
    originHash: varchar({ length: 64 }),
    externalId: varchar({ length: 100 }),
    frontImageUrl: varchar({ length: 500 }),
    frontImageAlt: varchar({ length: 1000 }),
    backImageUrl: varchar({ length: 500 }),
    backImageAlt: varchar({ length: 1000 }),
    frontSoundUrl: varchar({ length: 500 }),
    frontSoundText: varchar({ length: 500 }),
    frontSoundMs: integer(),
    backSoundUrl: varchar({ length: 500 }),
    backSoundText: varchar({ length: 500 }),
    backSoundMs: integer(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_pkey', columns: [t.id] }),
    index('flashcard_sourceId_idx').on(t.sourceId),
    index('flashcard_frontImageUrl_idx').on(t.frontImageUrl),
    index('flashcard_backImageUrl_idx').on(t.backImageUrl),
    index('flashcard_frontSoundUrl_idx').on(t.frontSoundUrl),
    index('flashcard_backSoundUrl_idx').on(t.backSoundUrl),
    uniqueIndex('flashcard_deckId_externalId_key').on(t.deckId, t.externalId),
    foreignKey({ name: 'flashcard_deckId_fkey', columns: [t.deckId], foreignColumns: [flashcardDeck.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'flashcard_sourceId_fkey', columns: [t.sourceId], foreignColumns: [flashcard.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcardReview = pgTable(
  'flashcard_review',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    cardId: text().notNull(),
    easeFactor: doublePrecision().notNull().default(2.5),
    intervalDays: integer().notNull().default(0),
    repetitions: integer().notNull().default(0),
    dueAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
    suspendedAt: timestamp({ precision: 3 }),
    suspendReason: varchar({ length: 8 }),
    lapses: integer().notNull().default(0),
    resetAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_review_pkey', columns: [t.id] }),
    index('flashcard_review_userId_dueAt_idx').on(t.userId, t.dueAt),
    uniqueIndex('flashcard_review_userId_cardId_key').on(t.userId, t.cardId),
    index('flashcard_review_cardId_idx').on(t.cardId),
    foreignKey({ name: 'flashcard_review_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'flashcard_review_cardId_fkey', columns: [t.cardId], foreignColumns: [flashcard.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcardReviewLog = pgTable(
  'flashcard_review_log',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    cardId: text().notNull(),
    deckId: text().notNull(),
    grade: integer().notNull(),
    intervalDays: integer().notNull(),
    easeFactor: doublePrecision().notNull(),
    reviewedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_review_log_pkey', columns: [t.id] }),
    index('flashcard_review_log_userId_reviewedAt_idx').on(t.userId, t.reviewedAt),
    index('flashcard_review_log_userId_deckId_reviewedAt_idx').on(t.userId, t.deckId, t.reviewedAt),
    index('flashcard_review_log_userId_cardId_reviewedAt_idx').on(t.userId, t.cardId, t.reviewedAt),
    index('flashcard_review_log_cardId_idx').on(t.cardId),
    foreignKey({ name: 'flashcard_review_log_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'flashcard_review_log_cardId_fkey', columns: [t.cardId], foreignColumns: [flashcard.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcardReminder = pgTable(
  'flashcard_reminder',
  {
    userId: text().notNull(),
    enabled: boolean().notNull().default(false),
    localTime: varchar({ length: 5 }).notNull(),
    timeZone: varchar({ length: 64 }).notNull(),
    nextAt: timestamp({ precision: 3 }),
    lastSentDay: varchar({ length: 10 }),
    sentSinceReview: integer().notNull().default(0),
    paused: boolean().notNull().default(false),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_reminder_pkey', columns: [t.userId] }),
    index('flashcard_reminder_enabled_nextAt_idx').on(t.enabled, t.nextAt),
    foreignKey({ name: 'flashcard_reminder_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const flashcardTestResult = pgTable(
  'flashcard_test_result',
  {
    id: bigserial({ mode: 'bigint' }),
    userId: text().notNull(),
    deckId: text().notNull(),
    total: integer().notNull(),
    correct: integer().notNull(),
    kinds: text().array(),
    durationMs: integer().notNull(),
    missedCardIds: text().array(),
    seed: integer().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'flashcard_test_result_pkey', columns: [t.id] }),
    index('flashcard_test_result_userId_deckId_createdAt_idx').on(t.userId, t.deckId, t.createdAt.desc().nullsFirst()),
    index('flashcard_test_result_deckId_idx').on(t.deckId),
    foreignKey({ name: 'flashcard_test_result_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'flashcard_test_result_deckId_fkey', columns: [t.deckId], foreignColumns: [flashcardDeck.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studyBuddyRequest = pgTable(
  'study_buddy_request',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    subjectKey: varchar({ length: 48 }).notNull(),
    subject: varchar({ length: 60 }).notNull(),
    lengthMin: integer().notNull(),
    mode: varchar({ length: 4 }).notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    expiresAt: timestamp({ precision: 3 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('waiting'),
    matchId: varchar({ length: 40 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'study_buddy_request_pkey', columns: [t.id] }),
    index('study_buddy_request_status_subjectKey_lengthMin_startsAt_idx').on(
      t.status,
      t.subjectKey,
      t.lengthMin,
      t.startsAt,
    ),
    index('study_buddy_request_userId_status_idx').on(t.userId, t.status),
    index('study_buddy_request_status_expiresAt_idx').on(t.status, t.expiresAt),
    foreignKey({ name: 'study_buddy_request_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studyBuddyMatch = pgTable(
  'study_buddy_match',
  {
    id: text().notNull().$defaultFn(cuid),
    roomCode: varchar({ length: 8 }).notNull(),
    subject: varchar({ length: 60 }).notNull(),
    lengthMin: integer().notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }).notNull(),
    userAId: text().notNull(),
    userBId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'study_buddy_match_pkey', columns: [t.id] }),
    uniqueIndex('study_buddy_match_roomCode_key').on(t.roomCode),
    index('study_buddy_match_userAId_startsAt_idx').on(t.userAId, t.startsAt),
    index('study_buddy_match_userBId_startsAt_idx').on(t.userBId, t.startsAt),
    foreignKey({ name: 'study_buddy_match_userAId_fkey', columns: [t.userAId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'study_buddy_match_userBId_fkey', columns: [t.userBId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studyPlan = pgTable(
  'study_plan',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    examDate: varchar({ length: 10 }).notNull(),
    topics: jsonb().$type<JsonValue>().notNull(),
    hoursByWeekday: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'study_plan_pkey', columns: [t.id] }),
    index('study_plan_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'study_plan_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const calcNotebook = pgTable(
  'calc_notebook',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'calc_notebook_pkey', columns: [t.id] }),
    index('calc_notebook_userId_updatedAt_idx').on(t.userId, t.updatedAt),
    foreignKey({ name: 'calc_notebook_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const calcGraph = pgTable(
  'calc_graph',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    title: varchar({ length: 80 }).notNull(),
    functions: text().array(),
    domainMin: doublePrecision(),
    domainMax: doublePrecision(),
    result: jsonb().$type<JsonValue>().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'calc_graph_pkey', columns: [t.id] }),
    index('calc_graph_userId_updatedAt_idx').on(t.userId, t.updatedAt.desc().nullsFirst()),
    foreignKey({ name: 'calc_graph_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const highlightCardLink = pgTable(
  'highlight_card_link',
  {
    id: text().notNull().$defaultFn(cuid),
    cardId: text().notNull(),
    highlightId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'highlight_card_link_pkey', columns: [t.id] }),
    uniqueIndex('highlight_card_link_cardId_key').on(t.cardId),
    index('highlight_card_link_highlightId_idx').on(t.highlightId),
    foreignKey({ name: 'highlight_card_link_cardId_fkey', columns: [t.cardId], foreignColumns: [flashcard.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'highlight_card_link_highlightId_fkey',
      columns: [t.highlightId],
      foreignColumns: [readingHighlight.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const deckSuggestion = pgTable(
  'deck_suggestion',
  {
    id: text().notNull().$defaultFn(cuid),
    deckId: text().notNull(),
    cardId: text().notNull(),
    suggesterId: text().notNull(),
    front: text().notNull(),
    back: text().notNull(),
    note: varchar({ length: 500 }),
    baseHash: varchar({ length: 64 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('open'),
    declineReason: varchar({ length: 200 }),
    decidedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deck_suggestion_pkey', columns: [t.id] }),
    index('deck_suggestion_deckId_status_createdAt_idx').on(t.deckId, t.status, t.createdAt),
    index('deck_suggestion_suggesterId_createdAt_idx').on(t.suggesterId, t.createdAt),
    index('deck_suggestion_cardId_idx').on(t.cardId),
    foreignKey({ name: 'deck_suggestion_deckId_fkey', columns: [t.deckId], foreignColumns: [flashcardDeck.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deck_suggestion_cardId_fkey', columns: [t.cardId], foreignColumns: [flashcard.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deck_suggestion_suggesterId_fkey', columns: [t.suggesterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const deckEditor = pgTable(
  'deck_editor',
  {
    deckId: text().notNull(),
    userId: text().notNull(),
    invitedById: text().notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    acceptedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'deck_editor_pkey', columns: [t.deckId, t.userId] }),
    index('deck_editor_userId_status_idx').on(t.userId, t.status),
    index('deck_editor_invitedById_status_idx').on(t.invitedById, t.status),
    foreignKey({ name: 'deck_editor_deckId_fkey', columns: [t.deckId], foreignColumns: [flashcardDeck.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deck_editor_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'deck_editor_invitedById_fkey', columns: [t.invitedById], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
