import { sql } from 'drizzle-orm';
import {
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

export const reportStatusEnum = pgEnum('ReportStatus', ['PENDING', 'REVIEWING', 'RESOLVED', 'DISMISSED']);

export type ReportStatus = (typeof reportStatusEnum.enumValues)[number];

export const reportReasonEnum = pgEnum('ReportReason', [
  'SPAM',
  'HARASSMENT',
  'HATE',
  'VIOLENCE',
  'SEXUAL',
  'SELF_HARM',
  'MISINFORMATION',
  'ILLEGAL',
  'OTHER',
]);

export type ReportReason = (typeof reportReasonEnum.enumValues)[number];

export const requestStatusEnum = pgEnum('RequestStatus', ['OPEN', 'PLANNED', 'IN_PROGRESS', 'SHIPPED', 'DECLINED']);

export type RequestStatus = (typeof requestStatusEnum.enumValues)[number];

export const feedback = pgTable(
  'feedback',
  {
    id: text().notNull().$defaultFn(cuid),
    category: text().notNull(),
    message: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    context: jsonb().$type<JsonValue>(),
    shotKey: varchar({ length: 300 }),
    status: varchar({ length: 12 }).notNull().default('new'),
    outcome: varchar({ length: 20 }),
    adminNote: varchar({ length: 1000 }),
    reply: varchar({ length: 1000 }),
    repliedAt: timestamp({ precision: 3 }),
    replyNotifiedAt: timestamp({ precision: 3 }),
    handledById: text(),
    updatedAt: timestamp({ precision: 3 }),
    assistiveTech: varchar({ length: 24 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feedback_pkey', columns: [t.id] }),
    index('feedback_userId_idx').on(t.userId),
    index('feedback_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    index('feedback_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'feedback_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const contentReport = pgTable(
  'content_report',
  {
    id: text().notNull().$defaultFn(cuid),
    reporterId: text().notNull(),
    reason: reportReasonEnum().notNull(),
    details: varchar({ length: 1000 }),
    entityType: varchar({ length: 32 }).notNull(),
    entityId: varchar({ length: 64 }).notNull(),
    targetUserId: text(),
    status: reportStatusEnum().notNull().default('PENDING'),
    resolvedById: text(),
    resolvedAt: timestamp({ precision: 3 }),
    moderatorNote: varchar({ length: 1000 }),
    reporterNotifiedAt: timestamp({ precision: 3 }),
    withdrawnAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'content_report_pkey', columns: [t.id] }),
    index('content_report_status_createdAt_idx').on(t.status, t.createdAt.desc().nullsFirst()),
    index('content_report_entityType_entityId_idx').on(t.entityType, t.entityId),
    index('content_report_reporterId_createdAt_idx').on(t.reporterId, t.createdAt.desc().nullsFirst()),
    index('content_report_status_entityType_entityId_idx').on(t.status, t.entityType, t.entityId),
    foreignKey({ name: 'content_report_reporterId_fkey', columns: [t.reporterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'content_report_resolvedById_fkey', columns: [t.resolvedById], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const contentRemoval = pgTable(
  'content_removal',
  {
    id: text().notNull().$defaultFn(cuid),
    reportId: text().notNull(),
    entityType: varchar({ length: 32 }).notNull(),
    entityId: varchar({ length: 64 }).notNull(),
    authorId: text().notNull(),
    removedAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    reversible: boolean().notNull(),
    reviewRequestedAt: timestamp({ precision: 3 }),
    reviewNote: varchar({ length: 500 }),
    reviewDecidedAt: timestamp({ precision: 3 }),
    reviewOutcome: varchar({ length: 8 }),
    reviewedById: text(),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'content_removal_pkey', columns: [t.id] }),
    uniqueIndex('content_removal_reportId_key').on(t.reportId),
    index('content_removal_authorId_removedAt_idx').on(t.authorId, t.removedAt.desc().nullsFirst()),
    index('content_removal_reviewDecidedAt_reviewRequestedAt_idx').on(t.reviewDecidedAt, t.reviewRequestedAt),
    foreignKey({ name: 'content_removal_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const featureRestriction = pgTable(
  'feature_restriction',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    feature: varchar({ length: 32 }).notNull(),
    reason: varchar({ length: 500 }).notNull(),
    adminId: text(),
    expiresAt: timestamp({ precision: 3 }),
    liftedAt: timestamp({ precision: 3 }),
    liftedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feature_restriction_pkey', columns: [t.id] }),
    index('feature_restriction_userId_feature_idx').on(t.userId, t.feature),
    index('feature_restriction_userId_createdAt_idx').on(t.userId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'feature_restriction_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'feature_restriction_adminId_fkey', columns: [t.adminId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const userBlock = pgTable(
  'user_block',
  {
    id: text().notNull().$defaultFn(cuid),
    blockerId: text().notNull(),
    blockedId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_block_pkey', columns: [t.id] }),
    index('user_block_blockedId_idx').on(t.blockedId),
    uniqueIndex('user_block_blockerId_blockedId_key').on(t.blockerId, t.blockedId),
    foreignKey({ name: 'user_block_blockerId_fkey', columns: [t.blockerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'user_block_blockedId_fkey', columns: [t.blockedId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const userMute = pgTable(
  'user_mute',
  {
    id: text().notNull().$defaultFn(cuid),
    muterId: text().notNull(),
    mutedId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    expiresAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'user_mute_pkey', columns: [t.id] }),
    index('user_mute_expiresAt_idx').on(t.expiresAt),
    uniqueIndex('user_mute_muterId_mutedId_key').on(t.muterId, t.mutedId),
    index('user_mute_mutedId_idx').on(t.mutedId),
    foreignKey({ name: 'user_mute_muterId_fkey', columns: [t.muterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'user_mute_mutedId_fkey', columns: [t.mutedId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const aiPersona = pgTable(
  'ai_persona',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    name: varchar({ length: 40 }).notNull(),
    tagline: varchar({ length: 120 }),
    systemPrompt: varchar({ length: 2000 }).notNull(),
    greeting: varchar({ length: 500 }),
    emoji: varchar({ length: 8 }),
    avatarUrl: varchar({ length: 500 }),
    isPublic: boolean().notNull().default(true),
    chatCount: integer().notNull().default(0),
    moderatedAt: timestamp({ precision: 3 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ai_persona_pkey', columns: [t.id] }),
    index('ai_persona_ownerId_idx').on(t.ownerId),
    index('ai_persona_isPublic_chatCount_idx').on(t.isPublic, t.chatCount.desc().nullsFirst()),
    foreignKey({ name: 'ai_persona_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const aiPersonaMessage = pgTable(
  'ai_persona_message',
  {
    id: text().notNull().$defaultFn(cuid),
    personaId: text().notNull(),
    userId: text().notNull(),
    role: varchar({ length: 12 }).notNull(),
    content: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'ai_persona_message_pkey', columns: [t.id] }),
    index('ai_persona_message_personaId_userId_createdAt_idx').on(t.personaId, t.userId, t.createdAt),
    index('ai_persona_message_userId_idx').on(t.userId),
    foreignKey({ name: 'ai_persona_message_personaId_fkey', columns: [t.personaId], foreignColumns: [aiPersona.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'ai_persona_message_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const emojiPack = pgTable(
  'emoji_pack',
  {
    id: text().notNull().$defaultFn(cuid),
    ownerId: text().notNull(),
    slug: varchar({ length: 48 }).notNull(),
    name: varchar({ length: 60 }).notNull(),
    description: varchar({ length: 300 }),
    kind: varchar({ length: 8 }).notNull().default('emoji'),
    coverUrl: varchar({ length: 500 }),
    visibility: varchar({ length: 8 }).notNull().default('public'),
    status: varchar({ length: 12 }).notNull().default('PENDING'),
    itemCount: integer().notNull().default(0),
    subscriberCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'emoji_pack_pkey', columns: [t.id] }),
    uniqueIndex('emoji_pack_slug_key').on(t.slug),
    index('emoji_pack_ownerId_createdAt_idx').on(t.ownerId, t.createdAt.desc().nullsFirst()),
    index('emoji_pack_status_visibility_subscriberCount_idx').on(
      t.status,
      t.visibility,
      t.subscriberCount.desc().nullsFirst(),
    ),
    foreignKey({ name: 'emoji_pack_ownerId_fkey', columns: [t.ownerId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const emojiPackItem = pgTable(
  'emoji_pack_item',
  {
    id: text().notNull().$defaultFn(cuid),
    packId: text().notNull(),
    name: varchar({ length: 32 }).notNull(),
    kind: varchar({ length: 8 }).notNull().default('emoji'),
    url: varchar({ length: 500 }).notNull(),
    alt: varchar({ length: 140 }).notNull(),
    animated: boolean().notNull().default(false),
    position: integer().notNull().default(0),
    usageCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'emoji_pack_item_pkey', columns: [t.id] }),
    index('emoji_pack_item_packId_position_idx').on(t.packId, t.position),
    uniqueIndex('emoji_pack_item_packId_name_key').on(t.packId, t.name),
    foreignKey({ name: 'emoji_pack_item_packId_fkey', columns: [t.packId], foreignColumns: [emojiPack.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const emojiPackSubscription = pgTable(
  'emoji_pack_subscription',
  {
    packId: text().notNull(),
    userId: text().notNull(),
    position: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'emoji_pack_subscription_pkey', columns: [t.packId, t.userId] }),
    index('emoji_pack_subscription_userId_position_idx').on(t.userId, t.position),
    foreignKey({ name: 'emoji_pack_subscription_packId_fkey', columns: [t.packId], foreignColumns: [emojiPack.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'emoji_pack_subscription_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const featureRequest = pgTable(
  'feature_request',
  {
    id: text().notNull().$defaultFn(cuid),
    authorId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    body: text().notNull(),
    status: requestStatusEnum().notNull().default('OPEN'),
    officialNote: text(),
    mergedIntoId: text(),
    voteCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feature_request_pkey', columns: [t.id] }),
    index('feature_request_status_voteCount_idx').on(t.status, t.voteCount.desc().nullsFirst()),
    index('feature_request_authorId_createdAt_idx').on(t.authorId, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'feature_request_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'feature_request_mergedIntoId_fkey',
      columns: [t.mergedIntoId],
      foreignColumns: [featureRequest.id],
    })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const featureRequestVote = pgTable(
  'feature_request_vote',
  {
    requestId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'feature_request_vote_pkey', columns: [t.requestId, t.userId] }),
    foreignKey({
      name: 'feature_request_vote_requestId_fkey',
      columns: [t.requestId],
      foreignColumns: [featureRequest.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'feature_request_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const fortuneCookie = pgTable(
  'fortune_cookie',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    text: varchar({ length: 140 }).notNull(),
    status: varchar({ length: 10 }).notNull().default('pending'),
    runDate: varchar({ length: 10 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    reviewedAt: timestamp({ precision: 3 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'fortune_cookie_pkey', columns: [t.id] }),
    uniqueIndex('fortune_cookie_runDate_key').on(t.runDate),
    index('fortune_cookie_status_createdAt_idx').on(t.status, t.createdAt),
    index('fortune_cookie_userId_createdAt_idx').on(t.userId, t.createdAt),
    foreignKey({ name: 'fortune_cookie_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const photoNomination = pgTable(
  'photo_nomination',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    dayKey: varchar({ length: 10 }).notNull(),
    imageUrl: varchar({ length: 500 }).notNull(),
    caption: varchar({ length: 140 }).notNull().default(''),
    votes: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'photo_nomination_pkey', columns: [t.id] }),
    index('photo_nomination_dayKey_votes_createdAt_idx').on(t.dayKey, t.votes.desc().nullsFirst(), t.createdAt),
    uniqueIndex('photo_nomination_userId_dayKey_key').on(t.userId, t.dayKey),
    foreignKey({ name: 'photo_nomination_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const photoVote = pgTable(
  'photo_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    nominationId: text().notNull(),
    userId: text().notNull(),
    dayKey: varchar({ length: 10 }).notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'photo_vote_pkey', columns: [t.id] }),
    index('photo_vote_nominationId_idx').on(t.nominationId),
    uniqueIndex('photo_vote_userId_dayKey_key').on(t.userId, t.dayKey),
    foreignKey({
      name: 'photo_vote_nominationId_fkey',
      columns: [t.nominationId],
      foreignColumns: [photoNomination.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'photo_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const translationSuggestion = pgTable(
  'translation_suggestion',
  {
    id: text().notNull().$defaultFn(cuid),
    userId: text().notNull(),
    locale: varchar({ length: 8 }).notNull(),
    ns: varchar({ length: 64 }).notNull(),
    key: varchar({ length: 200 }).notNull(),
    text: varchar({ length: 1000 }).notNull(),
    votes: integer().notNull().default(0),
    status: varchar({ length: 10 }).notNull().default('open'),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'translation_suggestion_pkey', columns: [t.id] }),
    index('translation_suggestion_locale_ns_key_idx').on(t.locale, t.ns, t.key),
    index('translation_suggestion_locale_status_idx').on(t.locale, t.status),
    uniqueIndex('translation_suggestion_userId_locale_ns_key_key').on(t.userId, t.locale, t.ns, t.key),
    foreignKey({ name: 'translation_suggestion_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const translationVote = pgTable(
  'translation_vote',
  {
    id: text().notNull().$defaultFn(cuid),
    suggestionId: text().notNull(),
    userId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'translation_vote_pkey', columns: [t.id] }),
    index('translation_vote_userId_idx').on(t.userId),
    uniqueIndex('translation_vote_suggestionId_userId_key').on(t.suggestionId, t.userId),
    foreignKey({
      name: 'translation_vote_suggestionId_fkey',
      columns: [t.suggestionId],
      foreignColumns: [translationSuggestion.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'translation_vote_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const contextNote = pgTable(
  'context_note',
  {
    id: text().notNull().$defaultFn(cuid),
    postId: text().notNull(),
    authorId: text().notNull(),
    body: varchar({ length: 500 }).notNull(),
    helpfulCount: integer().notNull().default(0),
    notCount: integer().notNull().default(0),
    visible: boolean().notNull().default(false),
    hidden: boolean().notNull().default(false),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'context_note_pkey', columns: [t.id] }),
    index('context_note_postId_visible_idx').on(t.postId, t.visible),
    index('context_note_authorId_idx').on(t.authorId),
    index('context_note_createdAt_idx').on(t.createdAt.desc().nullsFirst()),
    uniqueIndex('context_note_postId_authorId_key').on(t.postId, t.authorId),
    foreignKey({ name: 'context_note_postId_fkey', columns: [t.postId], foreignColumns: [rMHark.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'context_note_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const contextNoteRating = pgTable(
  'context_note_rating',
  {
    id: text().notNull().$defaultFn(cuid),
    noteId: text().notNull(),
    raterId: text().notNull(),
    helpful: boolean().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'context_note_rating_pkey', columns: [t.id] }),
    index('context_note_rating_raterId_createdAt_idx').on(t.raterId, t.createdAt.desc().nullsFirst()),
    uniqueIndex('context_note_rating_noteId_raterId_key').on(t.noteId, t.raterId),
    foreignKey({ name: 'context_note_rating_noteId_fkey', columns: [t.noteId], foreignColumns: [contextNote.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'context_note_rating_raterId_fkey', columns: [t.raterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studioChallenge = pgTable(
  'studio_challenge',
  {
    id: text().notNull().$defaultFn(cuid),
    title: varchar({ length: 120 }).notNull(),
    brief: varchar({ length: 1000 }).notNull(),
    sampleKey: varchar({ length: 200 }).notNull(),
    sampleName: varchar({ length: 120 }).notNull(),
    startsAt: timestamp({ precision: 3 }).notNull(),
    endsAt: timestamp({ precision: 3 }).notNull(),
    votingEndsAt: timestamp({ precision: 3 }).notNull(),
    winnerId: text(),
    finalizedAt: timestamp({ precision: 3 }),
    createdById: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_challenge_pkey', columns: [t.id] }),
    index('studio_challenge_startsAt_idx').on(t.startsAt.desc().nullsFirst()),
  ],
);

export const studioChallengeEntry = pgTable(
  'studio_challenge_entry',
  {
    id: text().notNull().$defaultFn(cuid),
    challengeId: text().notNull(),
    userId: text().notNull(),
    title: varchar({ length: 120 }).notNull(),
    linkUrl: varchar({ length: 500 }),
    audioKey: varchar({ length: 200 }),
    voteCount: integer().notNull().default(0),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_challenge_entry_pkey', columns: [t.id] }),
    index('studio_challenge_entry_challengeId_voteCount_idx').on(t.challengeId, t.voteCount.desc().nullsFirst()),
    index('studio_challenge_entry_userId_idx').on(t.userId),
    uniqueIndex('studio_challenge_entry_challengeId_userId_key').on(t.challengeId, t.userId),
    foreignKey({
      name: 'studio_challenge_entry_challengeId_fkey',
      columns: [t.challengeId],
      foreignColumns: [studioChallenge.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'studio_challenge_entry_userId_fkey', columns: [t.userId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const studioChallengeVote = pgTable(
  'studio_challenge_vote',
  {
    challengeId: text().notNull(),
    voterId: text().notNull(),
    entryId: text().notNull(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'studio_challenge_vote_pkey', columns: [t.challengeId, t.voterId] }),
    index('studio_challenge_vote_entryId_idx').on(t.entryId),
    index('studio_challenge_vote_voterId_idx').on(t.voterId),
    foreignKey({
      name: 'studio_challenge_vote_challengeId_fkey',
      columns: [t.challengeId],
      foreignColumns: [studioChallenge.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'studio_challenge_vote_voterId_fkey', columns: [t.voterId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({
      name: 'studio_challenge_vote_entryId_fkey',
      columns: [t.entryId],
      foreignColumns: [studioChallengeEntry.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const moderatorNote = pgTable(
  'moderator_note',
  {
    id: text().notNull().$defaultFn(cuid),
    subjectId: text().notNull(),
    authorId: text(),
    body: varchar({ length: 2000 }).notNull(),
    editedFrom: text().array().default([]),
    reportId: text(),
    strikeId: text(),
    pinned: boolean().notNull().default(false),
    deletedAt: timestamp({ precision: 3 }),
    deletedById: text(),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    updatedAt: timestamp({ precision: 3 })
      .notNull()
      .$onUpdate(() => new Date()),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'moderator_note_pkey', columns: [t.id] }),
    index('moderator_note_subjectId_pinned_createdAt_idx').on(t.subjectId, t.pinned, t.createdAt.desc().nullsFirst()),
    foreignKey({ name: 'moderator_note_subjectId_fkey', columns: [t.subjectId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'moderator_note_authorId_fkey', columns: [t.authorId], foreignColumns: [user.id] })
      .onDelete('set null')
      .onUpdate('cascade'),
  ],
);

export const moderationSweep = pgTable(
  'moderation_sweep',
  {
    id: text().notNull().$defaultFn(cuid),
    subjectId: text().notNull(),
    adminId: text().notNull(),
    windowFrom: timestamp({ precision: 3 }).notNull(),
    windowTo: timestamp({ precision: 3 }).notNull(),
    includePosts: boolean().notNull().default(true),
    includeReplies: boolean().notNull().default(true),
    reason: varchar({ length: 500 }).notNull(),
    withStrike: boolean().notNull().default(false),
    strikeId: varchar({ length: 40 }),
    status: varchar({ length: 12 }).notNull().default('PREVIEW'),
    phase: varchar({ length: 8 }).notNull().default('remove'),
    postCount: integer().notNull().default(0),
    replyCount: integer().notNull().default(0),
    removedCount: integer().notNull().default(0),
    restoredCount: integer().notNull().default(0),
    error: varchar({ length: 300 }),
    createdAt: timestamp({ precision: 3 })
      .notNull()
      .default(sql`CURRENT_TIMESTAMP`),
    confirmedAt: timestamp({ precision: 3 }),
    queuedAt: timestamp({ precision: 3 }),
    finishedAt: timestamp({ precision: 3 }),
    undoneAt: timestamp({ precision: 3 }),
    undoneById: varchar({ length: 40 }),
    heartbeatAt: timestamp({ precision: 3 }),
    reclaims: integer().notNull().default(0),
    claimedAt: timestamp({ precision: 3 }),
    reclaimedAt: timestamp({ precision: 3 }),
    cursorType: varchar({ length: 8 }),
    cursorAt: timestamp({ precision: 3 }),
    cursorId: varchar({ length: 40 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'moderation_sweep_pkey', columns: [t.id] }),
    index('moderation_sweep_status_heartbeatAt_idx').on(t.status, t.heartbeatAt),
    index('moderation_sweep_subjectId_createdAt_idx').on(t.subjectId, t.createdAt),
    foreignKey({ name: 'moderation_sweep_subjectId_fkey', columns: [t.subjectId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
    foreignKey({ name: 'moderation_sweep_adminId_fkey', columns: [t.adminId], foreignColumns: [user.id] })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);

export const moderationSweepItem = pgTable(
  'moderation_sweep_item',
  {
    sweepId: text().notNull(),
    entityType: varchar({ length: 8 }).notNull(),
    entityId: varchar({ length: 40 }).notNull(),
    removedAt: timestamp({ precision: 3 }).notNull(),
    undone: varchar({ length: 8 }),
  },
  (t): PgTableExtraConfigValue[] => [
    primaryKey({ name: 'moderation_sweep_item_pkey', columns: [t.sweepId, t.entityType, t.entityId] }),
    index('moderation_sweep_item_sweepId_undone_idx').on(t.sweepId, t.undone),
    foreignKey({
      name: 'moderation_sweep_item_sweepId_fkey',
      columns: [t.sweepId],
      foreignColumns: [moderationSweep.id],
    })
      .onDelete('cascade')
      .onUpdate('cascade'),
  ],
);
